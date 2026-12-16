// ═══════════════════════════════════════════════════════════════════════════════════════
// ÇOKLU UYAP — İCRA TAKİP SÜREÇLERİ SAYFASI (2026-11-15)
// ═══════════════════════════════════════════════════════════════════════════════════════
// Ana menüye (sol menü, #av-sidebar-wrapper) "İcra Takip Süreçleri" girişi eklenir; basınca içerik alanının
// üstünde bizim sayfamız açılır (görev çubuğu ve menü yerinde kalır).
//
// Pencere gibi davranır (kullanıcı isteği 16.11.2026: "iş akışı akıp gitsin, kayıp gitmesin"):
// • Görev çubuğunda kendi düğmesi var (CU.gorev, kaynak 'icra'): tıklayınca küçülür / öne gelir. Küçültülünce
//   sayfa silinmez, gizlenir: filtre, sayfa, seçili dosya paneli ve kaydırma yerinde kalır.
// • Menüde başka bir sayfaya gidilince sayfa kapanmaz, görev çubuğuna küçülür. Yalnız "Kapat" kapatır.
// • "UYAP'ta aç": dosya kartı bu sayfanın ÜSTÜNDE açılır (kart z ≤ 1590, sayfa 1400). Kart küçültülünce ya da
//   X ile kapatılınca kullanıcı kaldığı yere, bu sayfaya döner. Bu arada sayfa küçülmüşse de
//   (kartlar.js __cuKartKapaninca) yeniden öne gelir.
// Açık / küçük hâli sayfa yenilemesinden sonra da korunur (sessionStorage: '1' açık, 'k' küçük).
//
// Veri: ofis bilgisayarındaki büro veritabanı, /__cu__/veri/… uçları (src/icra_api.rs). Uçlar bütün büro
// kullanıcılarına açık (kullanıcı kararı 15.11.2026): bu bilgisayarda vekil, uzakta tünel cevaplar.
// UYAP'a istek atılmaz; yalnız "UYAP'ta aç" düğmesi dosyayı UYAP'ta bulup kendi kartını açar.
//
// Sekmeler: Dosya Listesi (dosya başına satır, 20.11.2026) · Süreçler (aşama şeridi + borçlu listesi + dosya paneli) ·
// Tebligatlar · Kesinleşme Süreleri · Resmî Tatiller.
//
// Liste (kullanıcı isteği 16.11.2026): her borçlunun BÜTÜN tebligatları (barkodları) satırında görünür. Kesinleşme,
// tebligat türü, tebliğ durumu ve mazbata başlıklarında "yaz ya da seç" kutusu var (UyapMasa'daki başlık kutuları):
// yazınca içinde geçenleri, listeden seçince tam o değeri süzer. Seçenekler adetleriyle sunucudan gelir ve diğer
// süzgeçlere göre daralır (boş sonuç veren seçenek görünmez). Tür + tebliğ + mazbata aynı tebligatta birlikte aranır.
// Seçili süzgeçler listenin üstünde etiket olarak durur; tek tıkla kalkar.
// Renkler tema değişkenlerinden (--cu-t-*, --cu-vurgu*); UYAP / Koyu temalarında kendi yedek değerleri.
(function() {
    'use strict';
    const anaCerceve = window.__uyapAnaCerceve ? window.__uyapAnaCerceve() : window.top === window;
    if (!anaCerceve || window.__cuIcraTakip) return;
    window.__cuIcraTakip = true;

    const UC = '/__cu__/veri/';
    const ACIK_ANAHTAR = 'cuIcraTakipAcik';
    const ASAMA_RENK = {
        takip_talebi: '#8a877e', odeme_emri: '#8a877e', teb_olusturuluyor: '#3f7fa3', ptt_veriliyor: '#3f7fa3',
        teblige_cikti: '#3f7fa3', teblig: '#b8901f', iade: '#c06a2f', itiraz: '#b84444', durduruldu: '#7a5fb0',
        kesinlesti: '#4f8a57', '': '#8a877e'
    };
    const ASAMA_KISA = {
        takip_talebi: 'Takip Talebi', odeme_emri: 'Ödeme Emri', teb_olusturuluyor: 'Tebligat Oluşturuluyor',
        ptt_veriliyor: "PTT'ye Veriliyor", teblige_cikti: 'Tebliğe Çıktı', teblig: 'Tebliğ', iade: 'İade',
        itiraz: 'İtiraz', durduruldu: 'Durduruldu', kesinlesti: 'Kesinleşti', '': 'Hesaplanmadı'
    };
    const SIRA = ['takip_talebi', 'odeme_emri', 'teb_olusturuluyor', 'ptt_veriliyor', 'teblige_cikti', 'teblig', 'kesinlesti'];

    // ── Yardımcılar ──
    // Uzun ad (firma unvanı, daire adı) en çok iki satır görünür; tam metin hücrenin ipucunda (kullanıcı kararı
    // 01.12.2026, uç veri sınaması: 85 karakterlik unvan satırı dört satıra çıkarıyordu).
    // Dosya penceresi → Ne oldu: uzun kartlar (araç / taşınmaz, takyidat tabloları, haciz adımları) açılır kapanır
    // (kullanıcı isteği 01.12.2026: "menü çok uzuyor"). Kartın ilk çocuğu (başlık: plaka / konu + durum) özet satırı
    // olur, `ozet` metni yanına eklenir; geri kalanı tıklayınca açılır. Açık / kapalı durum pencere açıkken
    // hatırlanır (d.katli). Sık açılıp kapandığı için animasyonsuz.
    function katla(kart, anahtar, acikVarsayilan, ozet) {
        const k = e('details', { sinif: kart.className + ' cu-katla' });
        Array.prototype.forEach.call(kart.attributes, function(a) { if (a.name !== 'class') k.setAttribute(a.name, a.value); });
        k.setAttribute('data-katla', anahtar);
        const bas = kart.firstChild;
        k.appendChild(e('summary', { title: 'Ayrıntıyı açmak / kapatmak için tıklayın' },
            [bas, ozet ? e('span', { sinif: 'alt cu-katla-ozet', metin: ozet }) : null]));
        while (kart.firstChild) k.appendChild(kart.firstChild);
        const durum = d.katli || (d.katli = {});
        if (anahtar in durum ? durum[anahtar] : acikVarsayilan) k.open = true;
        k.addEventListener('toggle', function() { durum[anahtar] = k.open; });
        return k;
    }
    // Bir bölümdeki bütün açılır kartları birlikte açan / kapatan küçük düğme.
    function katlaHepsi(ic) {
        const dugme = e('button', { sinif: 'i-dahasi cu-katla-hepsi', type: 'button', metin: 'Kartların hepsini aç' });
        const guncelle = function() {
            const l = ic.querySelectorAll('details.cu-katla');
            const acik = Array.prototype.some.call(l, function(x) { return x.open; });
            dugme.textContent = acik ? 'Kartların hepsini kapat' : 'Kartların hepsini aç';
            dugme.hidden = l.length < 2;
        };
        dugme.addEventListener('click', function() {
            const l = ic.querySelectorAll('details.cu-katla');
            const ac = !Array.prototype.some.call(l, function(x) { return x.open; });
            Array.prototype.forEach.call(l, function(x) { x.open = ac; });
        });
        ic.addEventListener('toggle', guncelle, true);
        setTimeout(guncelle, 0);
        return dugme;
    }
    function ikiSatir(metin, fazla) {
        return e('div', { sinif: 'i-2s' }, [e('span', { sinif: 'ad', metin: metin }),
            fazla > 0 ? e('span', { sinif: 'fazla', metin: '+' + fazla }) : null]);
    }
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
    function gunMetni(iso) {
        const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso || '');
        return m ? m[3] + '.' + m[2] + '.' + m[1] : '';
    }
    function bildir(m, tur) { if (window.__uyapBildirim) window.__uyapBildirim(m, tur); }
    const dar = function() { return !!(window.__cuDar && window.__cuDar()); };

    // Uzak cihazda istekler tünelden gider (webapp/sw.js). Tünel kopunca ya da ofis geç yanıt verince yanıt JSON değil,
    // "Tünel hatası: …" metnidir (06.12.2026: telefonda tebligat taranırken "beklenmeyen yanıt (502). Program güncel
    // olmayabilir" görüldü; program güncelmiş). Okuma (GET) isteği bir kez yeniden denenir; yazma isteği yinelenmez.
    async function cuFetch(url, opt) {
        const r = await fetch(url, opt);
        if ((r.status === 502 || r.status === 503) && !(opt && opt.method && opt.method !== 'GET')) {
            const t = await r.clone().text().catch(function() { return ''; });
            if (/^Tünel/.test(t)) {
                await new Promise(function(c) { setTimeout(c, 2000); });
                return fetch(url, opt);
            }
        }
        return r;
    }
    async function cuJson(r) {
        const t = await r.text().catch(function() { return ''; });
        try { const j = JSON.parse(t); if (j) return j; } catch (x) {}
        if (/^Tünel/.test(t) || r.status === 502 || r.status === 503)
            throw new Error('Ofis bilgisayarıyla bağlantı kurulamadı ya da yanıt gecikti (' + r.status + (t ? ': ' + t.slice(0, 120) : '') + '). Ofisteki program çalışıyorsa "Yeniden dene"ye basın.');
        throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + '). Program güncel olmayabilir.');
    }

    async function istek(uc, govde) {
        let r;
        try {
            r = await cuFetch(UC + uc, govde === undefined
                ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin',
                    headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) {
            throw new Error('Ofis bilgisayarına ulaşılamadı.');
        }
        const j = await cuJson(r);
        if (!j.ok) {
            if (j.kod === 'E-402') throw new Error('Büro veritabanı hazır değil (E-402). Ofis bilgisayarında program açık ve paylaşım başlamış olmalı.');
            throw new Error(j.error || 'İşlem yapılamadı.');
        }
        return j.veri;
    }

    // ── Stil ──
    function stilKur() {
        if (document.getElementById('cu-icra-stil')) return;
        const css = [
            '#cu-icra{--i-zemin:var(--cu-t-zemin,#f3f4f7);--i-yuzey:var(--cu-t-yuzey,#fff);--i-serit:var(--cu-t-serit,#f5f6fa);',
            '--i-kenar:var(--cu-t-kenar,#dee2e6);--i-yazi:var(--cu-t-yazi,#212529);--i-vurgu:var(--cu-vurgu,#2d4596);',
            '--i-vurgu-koyu:var(--cu-vurgu-koyu,#1f3277);--i-vurgu-zemin:var(--cu-vurgu-zemin,#e8ecf8);--i-vurgu-yazi:var(--cu-vurgu-yazi,#1f2f70);',
            '--i-soluk:color-mix(in srgb,var(--i-yazi) 74%,var(--i-yuzey));--i-silik:color-mix(in srgb,var(--i-yazi) 64%,var(--i-yuzey));',
            // --i-soluk kart yüzeyine göre ayarlı; doğrudan sayfa zemininde duran soluk yazılar (ipucu, sayım, seçim notu,
            // sayfalama) için zemine göre karışan ton (29.11.2026 karşıtlık taraması: Armonia'da 4,16 → eşik 4,5).
            '--i-soluk-z:color-mix(in srgb,var(--i-yazi) 82%,var(--i-zemin));',
            'position:fixed;z-index:1400;top:var(--cu-nav-yuk,60px);right:0;bottom:var(--cu-cubuk-yuk,44px);left:0;',
            'background:var(--i-zemin);color:var(--i-yazi);font:14px/1.45 "Segoe UI",system-ui,sans-serif;display:flex;flex-direction:column;overflow:hidden}',
            // Güneş: vurgu sarı; vurgu rengindeki yazılar (seçili sekme, etiketler, bağlantılar) beyaz zeminde okunmuyordu
            // (2026-11-23 karşıtlık taraması). Yazı olarak temanın koyu vurgu-yazı tonu kullanılır.
            'html[data-cu-tema="gunes"] #cu-icra{--i-vurgu-koyu:var(--cu-vurgu-yazi,#6b4a00)}',
            'html[data-cu-tema="koyu"] #cu-icra{--i-zemin:#1d2130;--i-yuzey:#2a2f40;--i-serit:#262b3b;--i-kenar:#3a4055;--i-yazi:#dedede;',
            '--i-vurgu:#3a55b5;--i-vurgu-koyu:#8ea2e6;--i-vurgu-zemin:#2c3554;--i-vurgu-yazi:#c3cdf2}',
            '#cu-icra *{box-sizing:border-box}',
            '#cu-icra button,#cu-icra input,#cu-icra select{font:inherit;color:inherit}',
            '#cu-icra .i-bas{display:flex;align-items:center;gap:14px;padding:14px 22px 0;flex-wrap:wrap}',
            '#cu-icra .i-bas h1{font-size:19px;margin:0;font-weight:600}',
            '#cu-icra .i-durum{color:var(--i-soluk);font-size:12.5px}',
            '#cu-icra .i-bosluk{flex:1}',
            '#cu-icra .i-sekmeler{display:flex;gap:2px;padding:10px 22px 0;border-bottom:1px solid var(--i-kenar)}',
            '#cu-icra .i-sekmeler button{background:none;border:0;border-bottom:2px solid transparent;padding:8px 12px;color:var(--i-soluk-z);cursor:pointer;margin-bottom:-1px}',
            '#cu-icra .i-sekmeler button.on{color:var(--i-vurgu-koyu);border-color:var(--i-vurgu);font-weight:600}',
            // Adım numarası (1.12.2026): Tebligat → Kesinleşme → Sorgu → Haciz sırasını gösterir.
            '#cu-icra .i-sekmeler .no{display:inline-flex;align-items:center;justify-content:center;min-width:19px;height:19px;border-radius:10px;margin-right:6px;',
            'font-size:11.5px;font-weight:700;background:none;border:1px solid var(--i-kenar);color:var(--i-yazi);vertical-align:1px}',
            '#cu-icra .i-sekmeler button.on .no{background:var(--i-vurgu-zemin);border-color:var(--i-vurgu);color:var(--i-vurgu-yazi)}',
            '#cu-icra .i-sekmeler .i-diger{margin-left:auto}',
            '#cu-icra .i-sekmeler .i-diger .ok{font-size:11px}',
            '#cu-icra .i-sekme-menu{position:absolute;z-index:30;min-width:220px;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:10px;',
            'box-shadow:0 8px 24px rgba(0,0,0,.16);padding:5px;display:flex;flex-direction:column}',
            '#cu-icra .i-sekme-menu button{background:none;border:0;border-radius:7px;padding:8px 12px;text-align:left;cursor:pointer;color:var(--i-yazi)}',
            '#cu-icra .i-sekme-menu button:hover,#cu-icra .i-sekme-menu button:focus-visible{background:var(--i-vurgu-zemin);color:var(--i-vurgu-yazi);outline:none}',
            '#cu-icra .i-sekme-menu button.on{font-weight:600}',
            // "(?) Bu ekran hakkında": açıklamalar düğmenin arkasında, uyarılar her zaman görünür (1.12.2026).
            '#cu-icra .i-dl-ipucu.i-ipucu{justify-content:flex-start;align-items:center;gap:6px 14px}',
            '#cu-icra .i-ipucu-ac{display:inline-flex;align-items:center;gap:6px;background:none;border:0;padding:2px 0;cursor:pointer;color:var(--i-soluk-z);font-size:12.5px}',
            '#cu-icra .i-ipucu-ac:hover{color:var(--i-yazi);text-decoration:underline}',
            '#cu-icra .i-ipucu-ac .soru{display:inline-flex;align-items:center;justify-content:center;width:17px;height:17px;border-radius:50%;border:1.5px solid currentColor;font-weight:700;font-size:11px}',
            '#cu-icra .i-ipucu .uyari{color:var(--i-yazi)}',
            '#cu-icra .i-ipucu-metin{flex-basis:100%;display:flex;flex-direction:column;gap:4px;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:10px;padding:10px 14px;color:var(--i-soluk)}',
            '#cu-icra .i-ipucu-metin[hidden]{display:none}',
            '#cu-icra .i-govde{flex:1;display:flex;min-height:0;position:relative}',
            '#cu-icra .i-ana{flex:1;overflow:auto;padding:16px 22px 22px;min-width:0}',
            '#cu-icra .i-asamalar{display:flex;gap:8px;margin-bottom:14px;overflow-x:auto;padding-bottom:2px}',
            '#cu-icra .i-asama{flex:1 0 96px;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;padding:9px 11px;text-align:left;cursor:pointer;min-width:96px;display:flex;flex-direction:column}',
            '#cu-icra .i-asama[hidden]{display:none}',
            '#cu-icra .i-asama .n{font-size:21px;font-weight:600;line-height:1.1}',
            // Kart adı kesilmez, iki satıra iner (1.12.2026: "Talep gönderildi, kesinleş…" okunmuyordu).
            '#cu-icra .i-asama .t{font-size:12px;color:var(--i-soluk);margin:2px 0 7px;line-height:1.3}',
            '#cu-icra .i-asama i{display:block;height:3px;border-radius:2px;margin-top:auto}',
            '#cu-icra .i-asama.on{border-color:var(--i-vurgu);box-shadow:0 0 0 2px var(--i-vurgu-zemin)}',
            '#cu-icra .i-arac{display:flex;gap:10px;align-items:center;margin-bottom:12px;flex-wrap:wrap}',
            // Araç çubuğunda iş grupları: etiket işin türünü ("UYAP'tan al:", "Kesinleşme:"), düğme nesnesini söyler.
            '#cu-icra .i-is-grubu{display:flex;gap:8px;align-items:center;flex-wrap:wrap}',
            '#cu-icra .i-is-grubu + .i-is-grubu{padding-left:12px;border-left:1px solid var(--i-kenar)}',
            '#cu-icra .i-is-etiket{font-size:12.5px;font-weight:600;color:var(--i-yazi);white-space:nowrap}',
            'html.cu-mobil #cu-icra .i-is-grubu + .i-is-grubu{padding-left:0;border-left:0}',
            '#cu-icra input[type=search],#cu-icra input[type=text],#cu-icra input[type=date],#cu-icra input[type=number],#cu-icra select{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:9px;padding:7px 10px;min-width:0}',
            '#cu-icra input[type=search]{flex:1;max-width:420px}',
            '#cu-icra .i-onay{display:flex;align-items:center;gap:6px;color:var(--i-soluk);cursor:pointer;user-select:none}',
            '#cu-icra .i-d{border:1px solid var(--i-kenar);background:var(--i-yuzey);border-radius:9px;padding:7px 13px;cursor:pointer;white-space:nowrap}',
            '@media (hover:hover) and (pointer:fine){#cu-icra .i-d:hover{border-color:var(--i-vurgu)}}',
            // Basma tepkisi (01.12.2026): düğme basılınca hafifçe küçülür; tıklamanın alındığı görülür.
            '#cu-icra .i-d{transition:transform 120ms var(--cu-ease-out,ease-out)}',
            '#cu-icra .i-d:not([disabled]):active{transform:scale(.97)}',
            '@media (hover:hover) and (pointer:fine){#cu-icra .i-d.ana:not([disabled]):hover{filter:brightness(1.08)}}',
            '#cu-icra .i-d.ana{background:var(--i-vurgu);border-color:var(--i-vurgu);color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-icra .i-d.kucuk{padding:4px 9px;font-size:12.5px;border-radius:8px;color:var(--i-soluk)}',
            // Küçük + dolu düğme (ör. panelde "Dosyayı UYAP'tan al"): üstteki soluk yazı rengi dolu
            // vurgu zemininde okunmuyordu (kullanıcı bildirimi 2026-11-23); yazı vurgu üstü rengine döner.
            '#cu-icra .i-d.kucuk.ana{color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-icra .i-d.tehlike{color:#b84444}',
            '#cu-icra .i-d[disabled]{opacity:.55;cursor:default}',
            '#cu-icra table{width:100%;border-collapse:separate;border-spacing:0;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;overflow:hidden}',
            '#cu-icra th{text-align:left;font-weight:600;font-size:12px;color:var(--i-soluk);background:var(--i-serit);padding:8px 12px;white-space:nowrap}',
            '#cu-icra td{padding:8px 12px;border-top:1px solid var(--i-kenar);vertical-align:top}',
            '#cu-icra tbody.tik{cursor:pointer}#cu-icra tbody.tik:hover td{background:var(--i-serit)}',
            '#cu-icra tbody.sec td{background:var(--i-vurgu-zemin)!important}',
            // Başlıktaki "yaz ya da seç" kutusu + açılır seçenek listesi
            '#cu-icra table.liste th{vertical-align:top}#cu-icra th.suz{min-width:150px}#cu-icra th.suz-dosya_no{min-width:112px}',
            '#cu-icra .i-kutu-s{position:relative;display:flex;margin-top:5px}',
            '#cu-icra .i-sir-sec{display:block;width:100%;margin-top:5px;font-weight:400;font-size:12.5px;padding:5px 6px;border-radius:8px}',
            '#cu-icra .i-kutu-s input{flex:1;min-width:0;width:100%;font-weight:400;font-size:12.5px;padding:5px 44px 5px 8px;border-radius:8px;text-overflow:ellipsis}',
            '#cu-icra .i-kutu-s.dolu input{border-color:var(--i-vurgu);background:var(--i-vurgu-zemin);color:var(--i-vurgu-yazi);font-weight:600}',
            '#cu-icra .i-kutu-s button{position:absolute;top:1px;bottom:1px;width:20px;border:0;background:none;color:var(--i-silik);cursor:pointer;padding:0;font-size:11px}',
            '#cu-icra .i-kutu-s .ok{right:3px}#cu-icra .i-kutu-s .sil{right:22px;font-size:13px}',
            '#cu-icra .i-kutu-s button:hover{color:var(--i-yazi)}',
            '#cu-icra .i-acilir{position:fixed;z-index:5;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:10px;box-shadow:0 10px 28px rgba(0,0,0,.18);',
            'max-height:320px;overflow:auto;padding:4px;min-width:220px;max-width:min(460px,calc(100vw - 16px));font-size:13px}',
            '#cu-icra .i-acilir .sec{display:flex;justify-content:space-between;gap:14px;padding:6px 9px;border-radius:7px;cursor:pointer;align-items:baseline}',
            '#cu-icra .i-acilir .sec:hover,#cu-icra .i-acilir .sec.imlec{background:var(--i-vurgu-zemin)}',
            '#cu-icra .i-acilir .sec.on{font-weight:600;color:var(--i-vurgu-koyu)}',
            '#cu-icra .i-acilir .sec .kt{flex:none;width:15px;height:15px;border:1.5px solid var(--i-kenar);border-radius:4px;align-self:center;display:flex;align-items:center;justify-content:center;font-size:11px;line-height:1;color:#fff}',
            '#cu-icra .i-acilir .sec.on .kt{background:var(--i-vurgu-koyu);border-color:var(--i-vurgu-koyu)}',
            '#cu-icra .i-acilir .sec .ad{flex:1;min-width:0}',
            '#cu-icra .i-acilir .sec span:last-child{color:var(--i-silik);font-size:12px;white-space:nowrap;font-weight:400}',
            '#cu-icra .i-acilir .yok{padding:8px 9px;color:var(--i-silik)}',
            '#cu-icra .i-secili{display:flex;gap:6px;flex-wrap:wrap;align-items:center;margin:-2px 0 12px;font-size:12.5px;color:var(--i-soluk)}',
            '#cu-icra .i-secili .et{display:inline-flex;gap:6px;align-items:center;background:var(--i-vurgu-zemin);color:var(--i-vurgu-yazi);border:0;border-radius:999px;padding:3px 6px 3px 11px;cursor:pointer;max-width:100%}',
            '#cu-icra .i-secili .et b{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:280px}',
            '#cu-icra .i-secili .et i{font-style:normal;opacity:.7;padding:0 4px}',
            '#cu-icra .i-suzgecler{display:flex;gap:8px;flex-wrap:wrap;margin-bottom:12px}',
            '#cu-icra .i-suzgecler .i-kutu-s{flex:1 1 150px;margin:0}',
            '#cu-icra .i-suzgecler.ust .i-kutu-s{flex:0 1 220px}',
            '#cu-icra .i-gt{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;padding:12px 14px;margin-bottom:12px}',
            '#cu-icra .i-gt-ust{display:flex;align-items:center;gap:8px;margin-bottom:6px}',
            '#cu-icra .i-gt-form{display:flex;gap:10px;align-items:center;flex-wrap:wrap;margin-top:8px}',
            '#cu-icra .i-gt-form select{max-width:340px}',
            '#cu-icra .i-gt-cubuk{height:8px;border-radius:5px;background:var(--i-serit);overflow:hidden;margin:8px 0 4px;border:1px solid var(--i-kenar)}',
            '#cu-icra .i-gt-cubuk i{display:block;height:100%;background:var(--i-vurgu);transition:width .4s}',
            '#cu-icra .i-gt-not{color:var(--i-soluk);font-size:12.5px}',
            '#cu-icra .i-gt-uyari{color:#a15c00;font-size:12.5px;margin-top:6px}',
            'html[data-cu-tema="koyu"] #cu-icra .i-gt-uyari{color:#f0b35a}',
            '#cu-icra .i-gt-rapor{margin:6px 0 0;padding:0;list-style:none;font-size:13px}',
            '#cu-icra .i-gt-rapor li{margin:2px 0}',
            '#cu-icra .i-gt-uyarilar{max-height:160px;overflow:auto;font-size:12px;color:var(--i-soluk);margin:4px 0 0;padding-left:18px}',
            '#cu-icra .i-gt details summary{cursor:pointer;color:var(--i-soluk);font-size:12.5px;margin-top:6px}',
            // Borçlunun tebligat satırları
            '#cu-icra td.tb{font-size:13px}',
            '#cu-icra tr.ek td{border-top:1px dashed var(--i-kenar)}',
            '#cu-icra td.tb.sol{opacity:.45}',
            '#cu-icra td.tb .uzun{display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;max-width:300px}',
            '#cu-icra .mz{display:inline-block;padding:1px 9px;border-radius:999px;font-size:12.5px;white-space:nowrap;background:color-mix(in srgb,#4f8a57 18%,var(--i-yuzey));color:color-mix(in srgb,#4f8a57 80%,var(--i-yazi))}',
            '#cu-icra .silik{color:var(--i-silik)}',
            '#cu-icra .i-dahasi{border:0;background:none;color:var(--i-vurgu-koyu);cursor:pointer;padding:0;font-size:12.5px}',
            '#cu-icra .i-dahasi:hover{text-decoration:underline}',
            '#cu-icra .dno{font-weight:600;white-space:nowrap}#cu-icra .alt{color:var(--i-soluk);font-size:12px}',
            '#cu-icra .chip{display:inline-block;padding:1px 9px;border-radius:999px;font-size:12.5px;font-weight:500;white-space:nowrap;',
            'background:color-mix(in srgb,var(--r) 14%,var(--i-yuzey));color:color-mix(in srgb,var(--r) 40%,var(--i-yazi))}',
            '#cu-icra .tarih{color:var(--i-silik);font-size:12px;margin-left:5px;white-space:nowrap}',
            '#cu-icra .uyari{color:#c06a2f;font-size:12px}',
            '#cu-icra .i-sayfa{display:flex;justify-content:space-between;align-items:center;color:var(--i-soluk);font-size:12.5px;margin-top:10px;gap:8px}',
            '#cu-icra .i-bilgi{background:var(--i-yuzey);border:1px dashed var(--i-kenar);border-radius:12px;padding:22px;color:var(--i-soluk);text-align:center}',
            '#cu-icra .i-hata{background:color-mix(in srgb,#b84444 12%,var(--i-yuzey));color:color-mix(in srgb,#b84444 80%,var(--i-yazi));border-radius:10px;padding:9px 13px;margin-bottom:12px}',
            // Dosya penceresi (30.11.2026): tam ekran; içerik 1366 genişliğe göre ortada.
            '#cu-dp{position:fixed;left:0;right:0;top:var(--cu-nav-yuk,60px);bottom:var(--cu-cubuk-yuk,44px);z-index:10;background:var(--i-zemin);color:var(--i-yazi);display:flex;flex-direction:column;font-size:13.5px}',
            '#cu-dp .dp-bas{display:flex;justify-content:space-between;align-items:center;gap:12px;padding:8px 20px;background:var(--i-yuzey);border-bottom:1px solid var(--i-kenar)}',
            '#cu-dp .dp-baslik{display:flex;align-items:center;gap:10px;flex-wrap:wrap;min-width:0}',
            '#cu-dp .dp-baslik h2{margin:0;font-size:18px}',
            '#cu-dp .dp-dugmeler{display:flex;gap:6px;flex:none}',
            '#cu-dp .dp-sekmeler{padding:0 20px;margin:0;background:var(--i-yuzey);border-bottom:1px solid var(--i-kenar)}',
            '#cu-dp .dp-ic{flex:1;overflow:auto}',
            '#cu-dp .dp-sayfa{max-width:1240px;margin:0 auto;padding:12px 20px 40px;box-sizing:border-box}',
            '#cu-dp .dp-izgara{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:12px;margin-bottom:12px}',
            '@media (max-width:900px){#cu-dp .dp-izgara{grid-template-columns:minmax(0,1fr)}}',
            // Telefon (1.12.2026, kullanıcı bulgusu: "Ne oldu"da düğmeler bütün pencereyi kaplıyordu). Yapışkan atlama
            // şeridi altı satıra yayılıp içeriği örtüyordu: tek satır, yana kayar. Üst bölüm sıkılaşır; bölüm başlığında
            // özet ad'ın altına iner (ad sıfır genişliğe ezilip kayboluyordu).
            '@media (max-width:700px){',
            'html #cu-dp .dp-bas{padding:6px 12px;gap:8px;align-items:flex-start}',
            'html #cu-dp .dp-baslik{gap:4px 6px}',
            'html #cu-dp .dp-baslik h2{font-size:16px}',
            'html #cu-dp .dp-baslik .alt{flex-basis:100%;font-size:12px;order:3}',
            'html #cu-dp .dp-baslik .sg-hap{font-size:11px;padding:1px 7px}',
            'html #cu-dp .dp-dugmeler{gap:4px}',
            'html #cu-dp .dp-serit{padding:4px 12px}',
            'html #cu-dp .dp-sekmeler{padding:0 8px}',
            'html #cu-dp .dp-sayfa{padding:8px 10px 32px}',
            'html #cu-dp .dp-atla{flex-wrap:nowrap;overflow-x:auto;scrollbar-width:none;padding:6px 0;margin:0 -10px;padding-left:10px;padding-right:10px}',
            'html #cu-dp .dp-atla::-webkit-scrollbar{display:none}',
            'html #cu-dp .dp-atla > *{flex:none}',
            'html #cu-dp .dp-atla .dp-pdf-ara{display:none}',
            'html #cu-dp .dp-atla button{white-space:nowrap}',
            'html #cu-dp .dp-bolum{scroll-margin-top:46px}',
            'html #cu-dp .dp-bolum > summary{flex-wrap:wrap;gap:2px 8px;padding:8px 10px}',
            'html #cu-dp .dp-bolum > summary .ad{min-width:0;flex:1 1 auto}',
            'html #cu-dp .dp-bolum > summary .ozet{flex:1 1 100%;padding-left:18px;font-size:12.5px}',
            'html #cu-dp .dp-bolum-ic{padding:2px 8px 10px}',
            'html #cu-dp .dp-nf-satir,html #cu-dp .dp-pk-izgara{grid-template-columns:minmax(0,1fr)}',
            'html #cu-dp .dp-adim{min-width:0}',
            'html #cu-dp .dp-is-ad{flex-basis:100%}',
            // Tablo kutusu yana kayar: kelime harf harf bölünmez (sütun en uzun kelime kadar kalır).
            'html #cu-dp table.dp-tablo td{overflow-wrap:break-word}',
            '}',
            '#cu-dp .dp-kart{margin:0;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:10px;padding:12px 14px}',
            '#cu-dp .dp-kart h3,#cu-dp .dp-alt-baslik{margin:0 0 8px;font-size:14px}',
            '#cu-dp .dp-kart .sat b{text-align:right;overflow-wrap:anywhere}',
            '#cu-dp .dp-not{color:var(--i-soluk);font-size:12.5px;margin-top:8px}',
            '#cu-dp .dp-atla{position:sticky;top:0;z-index:2;display:flex;flex-wrap:wrap;gap:6px;padding:6px 0 8px;background:var(--i-zemin)}',
            '#cu-dp .dp-bolum{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:10px;margin-bottom:8px;scroll-margin-top:52px}',
            '#cu-dp .dp-bolum > summary{display:flex;gap:12px;align-items:center;padding:9px 14px;cursor:pointer;list-style:none}',
            '#cu-dp .dp-bolum > summary::-webkit-details-marker{display:none}',
            '#cu-dp .dp-bolum > summary::before{content:"▸";color:var(--i-soluk);width:10px}',
            '#cu-dp .dp-bolum[open] > summary::before{content:"▾"}',
            '#cu-dp .dp-bolum > summary .ad{font-weight:600;min-width:210px}',
            '#cu-dp .dp-bolum > summary .ozet{color:var(--i-soluk);flex:1;min-width:0}',
            '#cu-dp .dp-bolum-ic{padding:2px 14px 14px}',
            '#cu-dp .dp-tablo-kap{overflow-x:auto}',
            '#cu-icra .i-panel .dp-tablo-kap{overflow-x:auto}',
            '#cu-icra .i-panel table.dp-tablo{width:100%;border-collapse:collapse;font-size:12px}',
            '#cu-icra .i-panel table.dp-tablo th{text-align:left;vertical-align:top;padding:3px 5px;border-bottom:1px solid var(--i-kenar);font-weight:600;white-space:nowrap;color:var(--i-yazi)}',
            '#cu-icra .i-panel table.dp-tablo th button{all:unset;cursor:pointer;font-weight:600}',
            '#cu-icra .i-panel table.dp-tablo th button:focus-visible{outline:2px solid var(--i-vurgu)}',
            '#cu-icra .i-panel table.dp-tablo th input{display:block;width:100%;min-width:44px;box-sizing:border-box;margin-top:3px;font:inherit;font-weight:400;padding:1px 4px;border:1px solid var(--i-kenar);border-radius:5px;background:var(--i-yuzey);color:var(--i-yazi)}',
            '#cu-icra .i-panel table.dp-tablo td{padding:4px 5px;border-bottom:1px solid var(--i-kenar);vertical-align:top;overflow-wrap:anywhere}',
            '#cu-icra .i-panel .dp-sayi{color:var(--i-soluk);font-size:12px;margin-top:4px}',
            '#cu-icra .hz-siralar{margin-top:4px}',
            '#cu-icra .hz-maas .hz-maas-durum{margin-top:4px;font-size:12.5px}',
            '#cu-icra .hz-maas .hz-talep{margin-top:4px;font-size:12.5px}',
            '#cu-icra .hz-maas .hz-talep summary{cursor:pointer}',
            '#cu-icra .hz-talep-metni{margin-top:4px;padding:6px 8px;border:1px dashed var(--i-kenar);border-radius:7px;background:var(--i-zemin);color:var(--i-yazi);font-size:12px;white-space:pre-wrap}',
            '#cu-dp .dp-maas-isv{display:flex;gap:6px;align-items:center;flex-wrap:wrap;margin-top:4px;font-size:12.5px}',
            '#cu-dp .dp-maas-satir{border-top:1px solid var(--i-kenar);padding-top:6px;margin-top:6px}',
            '#cu-dp .dp-maas-satir:first-of-type{border-top:0;margin-top:0;padding-top:0}',
            '#cu-dp .dp-maas-plan{margin-top:6px}',
            '#cu-dp .dp-maas-adim{margin:4px 0 0 18px;padding:0;font-size:12.5px}',
            '#cu-icra .hz-sira-ozet{font-size:12.5px;margin:2px 0 4px}',
            '#cu-icra table.dp-tablo tr.hz-bizim td{background:var(--i-vurgu-zemin,color-mix(in srgb,var(--i-vurgu) 12%,var(--i-yuzey)));color:var(--i-vurgu-yazi,var(--i-yazi));font-weight:600}',
            '#cu-icra table.dp-tablo tr.hz-sirasiz td{color:var(--i-soluk)}',
            '#cu-dp table.dp-tablo{width:100%;border-collapse:collapse;font-size:12.5px}',
            '#cu-dp table.dp-tablo th{text-align:left;vertical-align:top;padding:4px 6px;border-bottom:1px solid var(--i-kenar);font-weight:600;white-space:nowrap;color:var(--i-yazi)}',
            '#cu-dp table.dp-tablo th button{all:unset;cursor:pointer;font-weight:600}',
            '#cu-dp table.dp-tablo th button:focus-visible{outline:2px solid var(--i-vurgu)}',
            '#cu-dp table.dp-tablo th input{display:block;width:100%;min-width:60px;box-sizing:border-box;margin-top:3px;font:inherit;font-weight:400;padding:2px 5px;border:1px solid var(--i-kenar);border-radius:5px;background:var(--i-yuzey);color:var(--i-yazi)}',
            '#cu-dp table.dp-tablo td{padding:5px 6px;border-bottom:1px solid var(--i-kenar);vertical-align:top;overflow-wrap:anywhere}',
            '#cu-dp .dp-sayi{color:var(--i-soluk);font-size:12px;margin-top:4px}',
            '#cu-dp .dp-adres{font-size:12px}',
            '#cu-dp .dp-adres div + div{margin-top:3px}',
            '#cu-dp .dp-hesap-ayrac{border-top:1px solid var(--i-kenar);margin-top:4px;padding-top:4px}',
            '#cu-dp .dp-hesap-bakiye b{font-size:1.05em}',
            '#cu-dp .dp-mali-al{margin-top:8px}',
            '#cu-dp .dp-nf{border:1px solid var(--i-kenar);border-radius:10px;padding:10px 12px;margin-bottom:10px;background:var(--i-yuzey)}',
            '#cu-dp .dp-nf-satir{display:grid;grid-template-columns:190px 130px minmax(0,1fr) 150px minmax(0,1fr);gap:8px}',
            // Taraf telefonları (taraf_telefon.rs): numara kesilmez; ulaşılamayan numaranın üstü çizili.
            '#cu-dp .dp-tel{display:flex;flex-direction:column;gap:4px;font-size:12.5px;min-width:150px}',
            '#cu-dp .dp-tel-sat{display:flex;gap:6px;align-items:baseline;flex-wrap:wrap}',
            '#cu-dp .dp-tel-no{font-weight:600;white-space:nowrap;font-variant-numeric:tabular-nums}',
            '#cu-dp .dp-tel-sat.kapali .dp-tel-no{text-decoration:line-through;font-weight:400;color:var(--i-soluk)}',
            '#cu-dp .dp-tel button.dp-tel-is{all:unset;cursor:pointer;font-size:11.5px;color:var(--i-soluk);text-decoration:underline;text-underline-offset:2px}',
            '#cu-dp .dp-tel button.dp-tel-is:focus-visible{outline:2px solid var(--i-vurgu);outline-offset:1px}',
            '#cu-dp .dp-tel-hap{font-size:11px;font-weight:600;padding:1px 7px;border-radius:9px;background:var(--cu-d-uyari-zemin,#fdf3d7);color:var(--cu-d-uyari-yazi,#735507)}',
            '@media (hover:hover) and (pointer:fine){#cu-dp .dp-tel button.dp-tel-is:hover{color:var(--i-yazi)}}',
            '#cu-dp .dp-tel-form{display:flex;gap:6px;flex-wrap:wrap;align-items:center}',
            '#cu-dp .dp-tel-form input{font:inherit;font-size:12.5px;background:var(--i-yuzey);color:var(--i-yazi);border:1px solid var(--i-kenar);border-radius:6px;padding:3px 6px;width:130px;box-sizing:border-box}',
            '@media (max-width:900px){#cu-dp .dp-nf-satir{grid-template-columns:minmax(0,1fr) minmax(0,1fr)}}',
            '#cu-dp .dp-nf-alan{display:flex;flex-direction:column;gap:3px;font-size:12px;color:var(--i-yazi);min-width:0}',
            '#cu-dp .dp-nf > .dp-nf-alan{margin-top:8px}',
            '#cu-dp .dp-nf input,#cu-dp .dp-nf select,#cu-dp .dp-nf textarea{font:inherit;font-size:13px;background:var(--i-yuzey);color:var(--i-yazi);border:1px solid var(--i-kenar);border-radius:7px;padding:5px 8px;min-width:0;box-sizing:border-box;width:100%}',
            '#cu-dp .dp-nf textarea{resize:vertical;min-height:58px}',
            '#cu-dp .dp-nf-hata{color:var(--cu-d-hata-yazi,#9b2c2c);font-size:12.5px;margin-top:4px}',
            '#cu-dp .dp-nf-hata:empty{display:none}',
            '#cu-dp .dp-nf-alt{display:flex;align-items:center;gap:10px;flex-wrap:wrap;margin-top:8px}',
            '#cu-dp .dp-nf-alt .dp-not{margin-top:0}',
            '#cu-dp .dp-nf-metin{white-space:pre-wrap;min-width:220px}',
            '#cu-dp .dp-sorgu-borclu{border-top:1px solid var(--i-kenar);padding-top:8px;margin-top:8px}',
            '#cu-dp .dp-sorgu-sonuc{border-top:1px solid var(--i-kenar);padding-top:10px;margin-top:12px}',
            '#cu-dp .dp-mz{display:flex;flex-direction:column;align-items:flex-start;gap:3px}',
            '#cu-dp .dp-sorgu-sonuc .sat{display:flex;justify-content:space-between;gap:12px;padding:3px 0;border-bottom:1px dashed var(--i-kenar)}',
            '#cu-dp .dp-sorgu-sonuc .sat b{text-align:right;overflow-wrap:anywhere}',
            '#cu-dp .dp-sorgu-borclu .i-sorgu{margin-top:4px!important;padding-top:0!important;border-top:0!important}',
            '#cu-dp .dp-sgk{border:1px solid var(--i-kenar);border-radius:8px;padding:6px 10px;margin-top:10px}',
            '#cu-dp .dp-sgk > summary{cursor:pointer;padding:2px 0}',
            '#cu-dp .dp-sgk-baslik{margin:10px 0 4px;font-size:13px}',
            '#cu-dp .dp-sgk-alt{font-size:12.5px;margin-top:4px}',
            // 4. aşama: iş şeridi (UYAP kartındaki iş bandının karşılığı), iş satırı, adım hücresi, iş kutusu.
            '#cu-dp .dp-serit{padding:5px 20px;background:color-mix(in srgb,var(--i-vurgu) 9%,var(--i-yuzey));border-bottom:1px solid var(--i-kenar);display:flex;flex-direction:column;gap:3px}',
            '#cu-dp .dp-serit.gec{box-shadow:inset 3px 0 0 var(--cu-d-kritik,#b84444)}',
            '#cu-dp .dp-serit-bas{display:flex;align-items:center;gap:8px;flex-wrap:wrap;font-size:12.5px}',
            '#cu-dp .dp-serit-bas .i-bosluk{flex:1}',
            '#cu-dp .dp-is{display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;font-size:12.5px;padding:2px 0}',
            '#cu-dp .dp-is.gec .dp-is-bilgi{color:var(--cu-d-kritik-yazi,#9b2c2c)}',
            '#cu-dp .dp-is-ad{min-width:0;flex:1 1 260px}',
            '#cu-dp .dp-is-bilgi{color:var(--i-yazi);margin-left:6px}',
            '#cu-dp .dp-is-d{display:flex;gap:4px;flex-wrap:wrap;align-items:center}',
            '#cu-dp .dp-is-belge{all:unset;box-sizing:border-box;cursor:pointer;min-width:0;flex:1 1 260px;border-radius:5px;padding:1px 3px;margin:-1px -3px}',
            '#cu-dp .dp-is-belge:hover{background:color-mix(in srgb,var(--i-vurgu) 8%,transparent)}',
            '#cu-dp .dp-is-belge:hover b{text-decoration:underline;text-underline-offset:2px}',
            '#cu-dp .dp-is-belge:focus-visible{outline:2px solid var(--i-vurgu);outline-offset:1px}',
            '#cu-dp .dp-is-belge-i{display:inline-block;margin-left:6px;padding:0 6px;border-radius:9px;font-size:11px;line-height:16px;border:1px solid var(--i-kenar);color:var(--i-soluk)}',
            // Belge penceresi (02.12.2026): sağ yarıda, arkadaki pencere kullanılabilir; "Büyüt" ile tam ekran.
            '.cu-belge-satir{display:flex;align-items:center;gap:10px;flex-wrap:wrap;justify-content:space-between;border:1px solid var(--i-kenar,#d9dce4);border-radius:8px;padding:6px 10px;margin-bottom:10px;background:var(--i-yuzey,#fff);font-size:13px}',
            '#cu-belge-pencere{position:fixed;top:var(--cu-nav-yuk,60px);bottom:var(--cu-cubuk-yuk,44px);right:0;width:min(760px,50vw);min-width:min(520px,100vw);z-index:1450;',
            'background:var(--cu-t-yuzey,#fff);color:var(--cu-t-yazi,#1f2330);border-left:1px solid var(--cu-t-kenar,#d9dce4);box-shadow:-10px 0 28px rgba(15,18,28,.14);',
            'display:flex;flex-direction:column;font:13.5px/1.45 "Segoe UI",system-ui,sans-serif;animation:cuBpGir 200ms cubic-bezier(.23,1,.32,1)}',
            '#cu-belge-pencere.buyuk{left:0;width:auto;min-width:0}',
            '@keyframes cuBpGir{from{opacity:0;transform:translateX(24px)}to{opacity:1;transform:none}}',
            '@media (prefers-reduced-motion:reduce){#cu-belge-pencere{animation:none}}',
            '#cu-belge-pencere .bp-ust{border-bottom:1px solid var(--cu-t-kenar,#d9dce4);padding:8px 12px 6px;display:flex;flex-direction:column;gap:4px}',
            '#cu-belge-pencere .bp-bas{display:flex;align-items:center;gap:6px}',
            '#cu-belge-pencere .bp-bosluk{flex:1}',
            '#cu-belge-pencere .bp-ad{font-size:14px}',
            '#cu-belge-pencere .bp-sekmeler{display:inline-flex;border:1px solid var(--cu-t-kenar,#c9cdd6);border-radius:8px;overflow:hidden}',
            '#cu-belge-pencere .bp-sekme{font:inherit;font-size:13px;padding:4px 14px;border:0;background:transparent;color:inherit;cursor:pointer}',
            '#cu-belge-pencere .bp-sekme + .bp-sekme{border-left:1px solid var(--cu-t-kenar,#c9cdd6)}',
            '#cu-belge-pencere .bp-sekme.on{background:var(--cu-vurgu,#3b5b4a);color:var(--cu-vurgu-uzeri,#fff);font-weight:600}',
            '#cu-belge-pencere .bp-d{font:inherit;font-size:12.5px;padding:4px 12px;border:1px solid var(--cu-t-kenar,#c9cdd6);border-radius:7px;background:var(--cu-t-yuzey,#fff);color:inherit;cursor:pointer;transition:transform 120ms ease-out}',
            '#cu-belge-pencere .bp-d.ana{background:var(--cu-vurgu,#3b5b4a);border-color:var(--cu-vurgu,#3b5b4a);color:var(--cu-vurgu-uzeri,#fff);font-weight:600;margin-left:10px}',
            '#cu-belge-pencere .bp-d:active,#cu-belge-pencere .bp-sekme:active{transform:scale(.97)}',
            '#cu-belge-pencere button:focus-visible{outline:2px solid var(--cu-vurgu,#3b5b4a);outline-offset:1px}',
            '#cu-belge-pencere .bp-bilgi,#cu-belge-pencere .bp-soluk{color:color-mix(in srgb,currentColor 72%,transparent);font-size:12.5px}',
            '#cu-belge-pencere .bp-karar{display:flex;align-items:center;gap:4px;font-size:13.5px}',
            '#cu-belge-pencere .bp-karar.k-kabul b{color:var(--cu-d-iyi-yazi,#2d6236)}',
            '#cu-belge-pencere .bp-karar.k-ret b{color:var(--cu-d-kritik-yazi,#9b2c2c)}',
            '#cu-belge-pencere .bp-karar.k-kismen b{color:var(--cu-d-uyari-yazi,#735507)}',
            '#cu-belge-pencere .bp-kalemler{margin:0;padding-left:18px;font-size:12.5px;max-height:96px;overflow:auto}',
            '#cu-belge-pencere .bp-govde{flex:1;min-height:0;display:flex;flex-direction:column;background:var(--cu-t-zemin,#f3f4f7)}',
            '#cu-belge-pencere .bp-govde iframe{flex:1;border:0;width:100%;min-height:0;background:#fff}',
            '#cu-belge-pencere .bp-not{padding:14px 16px 0;color:color-mix(in srgb,currentColor 78%,transparent)}',
            '#cu-belge-pencere .bp-not.hata{color:var(--cu-d-kritik-yazi,#9b2c2c)}',
            '#cu-belge-pencere .bp-metin{margin:12px 16px 16px;overflow:auto;padding:16px 20px;white-space:pre-wrap;overflow-wrap:anywhere;font-size:14px;line-height:1.6;max-width:80ch;background:var(--cu-t-yuzey,#fff);border:1px solid var(--cu-t-kenar,#d9dce4);border-radius:8px}',
            '#cu-dp .dp-adim{display:flex;flex-direction:column;gap:4px;min-width:230px}',
            '#cu-dp .dp-adim .dp-is{border:1px solid var(--i-kenar);border-radius:7px;padding:3px 6px;background:var(--i-zemin)}',
            '#cu-dp .dp-kalem{font-weight:600;font-size:12px}',
            '#cu-dp .dp-is-karti{margin-top:12px}',
            '#cu-dp .dp-pdf{display:flex;gap:6px;justify-content:flex-end;flex-wrap:wrap;margin-bottom:8px}',
            '#cu-dp .dp-atla .dp-pdf-ara{flex:1}',
            '#cu-dp .dp-is-alt{display:flex;gap:10px;align-items:center;flex-wrap:wrap;margin-top:8px}',
            '#cu-dp .dp-adim-sec{font:inherit;font-size:12px;background:var(--i-yuzey);color:var(--i-yazi);border:1px solid var(--i-kenar);border-radius:6px;padding:2px 4px;max-width:180px}',
            '#cu-dp .dp-po{position:absolute;inset:0;z-index:5;background:rgba(0,0,0,.35);display:flex;align-items:flex-start;justify-content:center;padding-top:60px}',
            '#cu-dp .dp-pk{background:var(--i-yuzey);color:var(--i-yazi);border:1px solid var(--i-kenar);border-radius:12px;padding:12px 16px;width:min(640px,calc(100vw - 32px));max-height:calc(100% - 80px);overflow:auto;box-shadow:0 10px 30px rgba(0,0,0,.25)}',
            '#cu-dp .dp-pk-bas{display:flex;justify-content:space-between;align-items:center;gap:8px}',
            '#cu-dp .dp-pk-bas h3{margin:0;font-size:15px}',
            '#cu-dp .dp-pk-is{margin:6px 0 4px}',
            '#cu-dp .dp-pk-izgara{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:8px;margin-top:8px}',
            '#cu-dp .dp-pk .dp-nf-alan{margin-top:6px}',
            '#cu-dp .dp-pk input,#cu-dp .dp-pk select,#cu-dp .dp-pk textarea{font:inherit;font-size:13px;background:var(--i-yuzey);color:var(--i-yazi);border:1px solid var(--i-kenar);border-radius:7px;padding:5px 8px;min-width:0;box-sizing:border-box;width:100%}',
            '#cu-dp .dp-pk-etiket{display:flex;gap:5px;flex-wrap:wrap;align-items:center;margin-top:8px}',
            '#cu-dp .dp-cip{font:inherit;font-size:12px;border:1px solid var(--i-kenar);background:var(--i-yuzey);color:var(--i-yazi);border-radius:999px;padding:2px 9px;cursor:pointer}',
            '#cu-dp .dp-cip.sec{background:var(--i-vurgu);border-color:var(--i-vurgu);color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-dp .dp-cip:disabled{cursor:default;opacity:.85}',
            '#cu-dp .dp-pk-tamam{margin-top:8px;font-weight:600}',
            '#cu-dp .dp-nf-ek{margin-top:8px}',
            '#cu-dp .dp-nf-secler{display:flex;gap:16px;flex-wrap:wrap;font-size:12.5px}',
            '#cu-dp .dp-nf-sec{display:flex;align-items:center;gap:5px;cursor:pointer}',
            '#cu-dp .dp-nf-sec input{width:auto!important}',
            '#cu-dp .dp-nf-satir2{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;margin-top:6px}',
            '@media (max-width:700px){#cu-dp .dp-pk-izgara,#cu-dp .dp-nf-satir2{grid-template-columns:minmax(0,1fr)}}',
            '#cu-dp .dp-farkli{color:var(--cu-d-uyari-yazi,#735507);font-weight:600}',
            '#cu-icra .i-panel{width:470px;max-width:100%;background:var(--i-yuzey);border-left:1px solid var(--i-kenar);display:flex;flex-direction:column;box-shadow:-10px 0 24px rgba(0,0,0,.06)}',
            '#cu-icra .i-panel .p-bas{padding:14px 18px 0}',
            '#cu-icra .i-panel h2{font-size:17px;margin:0}',
            '#cu-icra .i-rozet{display:flex;gap:6px;flex-wrap:wrap;margin:8px 0 10px}',
            '#cu-icra .i-gruplar{display:flex;gap:6px;flex-wrap:wrap;margin:6px 0 8px}',
            '#cu-icra .i-grup{border:1px solid var(--i-kenar);background:var(--i-yuzey);color:var(--i-yazi);border-radius:999px;padding:3px 11px;font-size:12.5px;cursor:pointer}',
            '#cu-icra .i-grup b{color:var(--i-soluk);font-weight:600}',
            '#cu-icra .i-grup.aktif{background:var(--cu-vurgu,#3f7fa3);border-color:var(--cu-vurgu,#3f7fa3);color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-icra .i-grup.aktif b{color:inherit}',
            '#cu-icra .h89{display:inline-flex;gap:3px}',
            '#cu-icra .i-rozet span{background:var(--i-zemin);color:var(--i-soluk);border-radius:999px;padding:2px 10px;font-size:12.5px}',
            '#cu-icra .i-panel .p-ic{flex:1;overflow:auto;padding:12px 18px 18px}',
            '#cu-icra .i-kart{border:1px solid var(--i-kenar);border-radius:12px;padding:11px 13px;margin-bottom:10px}',
            '#cu-icra .i-kart .b{display:flex;justify-content:space-between;gap:8px;align-items:flex-start}',
            '#cu-icra .i-kart .ad{font-weight:600}',
            '#cu-icra .sat{display:flex;justify-content:space-between;gap:12px;font-size:13px;margin-top:5px;color:var(--i-soluk)}',
            '#cu-icra .sat b{color:var(--i-yazi);font-weight:500;text-align:right}',
            '#cu-icra .i-ilerleme{display:flex;gap:3px;margin:9px 0 2px}',
            '#cu-icra .i-ilerleme i{flex:1;height:5px;border-radius:3px;background:var(--i-kenar)}',
            '#cu-icra .i-ilerleme i.d{background:var(--i-vurgu)}',
            '#cu-icra .i-eylem{display:flex;gap:6px;flex-wrap:wrap;margin-top:9px;align-items:center}',
            '#cu-icra .bolum{font-size:11.5px;letter-spacing:.04em;color:var(--i-silik);text-transform:uppercase;margin:6px 0 8px;font-weight:600}',
            '#cu-icra .i-olay{border-left:2px solid var(--i-kenar);padding:0 0 12px 12px;margin-left:4px;position:relative}',
            '#cu-icra .i-olay:before{content:"";position:absolute;left:-5px;top:5px;width:8px;height:8px;border-radius:50%;background:var(--i-vurgu)}',
            '#cu-icra .i-form{display:flex;gap:8px;flex-wrap:wrap;align-items:center;background:var(--i-serit);border-radius:10px;padding:10px;margin:10px 0}',
            '#cu-icra .i-iki{display:grid;grid-template-columns:minmax(0,1fr) 340px;gap:16px;align-items:start}',
            '#cu-icra .i-kutu{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:14px;padding:16px}',
            '#cu-icra .i-kutu h3{margin:0 0 4px;font-size:15px}#cu-icra .i-kutu p{margin:0 0 10px;color:var(--i-soluk);font-size:13px}',
            '#cu-icra .gun{display:inline-block;min-width:54px;text-align:center;border:1px solid var(--i-kenar);border-radius:8px;padding:2px 8px;background:var(--i-zemin);font-weight:600}',
            '#cu-icra .i-sarı{background:color-mix(in srgb,#b8901f 16%,var(--i-yuzey));border-radius:10px;padding:8px 12px;font-size:12.5px;margin-top:10px}',
            // Tebligatlar: dosya grupları kalın çizgiyle ayrılır; tekrarlanan dosya bilgileri soluk
            '#cu-icra table.teb th.suz{min-width:128px}#cu-icra table.teb th.suz-dosya_no{min-width:104px}',
            '#cu-icra table.teb td{font-size:13px}#cu-icra table.teb tbody.teb-dosya tr:first-child td{border-top:2px solid var(--i-kenar)}',
            '#cu-icra table.teb td.tekrar{color:var(--i-silik)}',
            '#cu-icra .i-sirala{cursor:pointer;user-select:none}#cu-icra .i-sirala:hover{color:var(--i-vurgu-koyu)}',
            '#cu-icra .i-ortu{position:fixed;inset:0;background:rgba(0,0,0,.35);z-index:20;display:flex;align-items:center;justify-content:center}',
            '#cu-icra .i-pencere{background:var(--i-yuzey);border-radius:14px;padding:14px 16px;width:min(1100px,calc(100vw - 24px));max-height:calc(100vh - 60px);max-height:calc(100dvh - 60px);display:flex;flex-direction:column;box-shadow:0 18px 50px rgba(0,0,0,.25)}',
            '#cu-icra .i-pencere-ic{flex:1;overflow:auto;min-height:120px}',
            // Güncelleme değişiklikleri (1.12.2026): dosya penceresi (z 10) bu pencerenin üstünde açılır.
            '#cu-icra .i-degisim-ortu{z-index:5}',
            '#cu-icra .i-degisim .i-gt-ust{display:flex;align-items:center;gap:10px;margin-bottom:8px;flex-wrap:wrap}',
            '#cu-icra .i-degisim .i-gt-ust select{max-width:520px}',
            '#cu-icra .i-degisim-turler{display:flex;gap:6px;flex-wrap:wrap;margin:8px 0}',
            '#cu-icra .i-degisim-turler button.on{background:var(--i-vurgu-zemin);border-color:var(--i-vurgu);color:var(--i-vurgu-yazi);font-weight:600}',
            '#cu-icra .i-degisim-ozet{display:flex;align-items:center;gap:8px 14px;flex-wrap:wrap;margin-top:6px;padding:8px 10px;border-radius:9px;background:var(--i-serit)}',
            '#cu-icra .i-degisim table.dp-tablo{width:100%;border-collapse:collapse;font-size:12.5px}',
            '#cu-icra .i-degisim table.dp-tablo th{text-align:left;vertical-align:top;padding:3px 5px;border-bottom:1px solid var(--i-kenar);font-weight:600;white-space:nowrap;color:var(--i-yazi);position:sticky;top:0;background:var(--i-yuzey)}',
            '#cu-icra .i-degisim table.dp-tablo th button{all:unset;cursor:pointer;font-weight:600}',
            '#cu-icra .i-degisim table.dp-tablo th button:focus-visible{outline:2px solid var(--i-vurgu)}',
            '#cu-icra .i-degisim table.dp-tablo th input{display:block;width:100%;min-width:44px;box-sizing:border-box;margin-top:3px;font:inherit;font-weight:400;padding:1px 4px;border:1px solid var(--i-kenar);border-radius:5px;background:var(--i-yuzey);color:var(--i-yazi)}',
            '#cu-icra .i-degisim table.dp-tablo td{padding:4px 5px;border-bottom:1px solid var(--i-kenar);vertical-align:top;overflow-wrap:anywhere}',
            '#cu-icra .i-degisim table.dp-tablo tr.tik{cursor:pointer}',
            '#cu-icra .i-degisim table.dp-tablo tr.tik:hover td,#cu-icra .i-degisim table.dp-tablo tr.tik:focus-visible td{background:var(--i-vurgu-zemin)}',
            '#cu-icra .i-degisim .dp-sayi{font-size:12px;color:var(--i-soluk);margin-top:4px}',
            '#cu-icra .i-degisim-alt{display:flex;align-items:center;justify-content:space-between;gap:8px 14px;flex-wrap:wrap;margin-top:6px}',
            '#cu-menu-icra .SidebarLabel{font-weight:600}',
            '#cu-menu-icra.on > li > a{background:var(--cu-vurgu-zemin,#e8ecf8)}',
            // Dosya Listesi: sade tablo, başlığa tıklayınca süzgeç penceresi (20.11.2026)
            '#cu-icra .i-seg{display:inline-flex;gap:2px;background:var(--i-serit);border:1px solid var(--i-kenar);border-radius:9px;padding:2px}',
            '#cu-icra .i-seg button{border:0;background:none;padding:5px 14px;border-radius:7px;color:var(--i-soluk);cursor:pointer}',
            '#cu-icra .i-seg button.on{background:var(--i-yuzey);color:var(--i-yazi);font-weight:600;box-shadow:0 1px 2px rgba(0,0,0,.08)}',
            '#cu-icra .i-dl-sayi{font-size:14px;color:var(--i-soluk)}#cu-icra .i-dl-sayi b{font-size:18px;font-weight:600;color:var(--i-yazi)}',
            '#cu-icra .i-dl-alan{display:flex;flex-direction:column;gap:5px}',
            '#cu-icra .i-dl-alan > span{font-size:12px;font-weight:500;color:var(--i-soluk)}',
            '#cu-icra .i-dl-tarih{display:flex;align-items:center;gap:6px;color:var(--i-silik)}',
            '#cu-icra .i-dl-suzgec{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;padding:12px 16px;display:flex;flex-wrap:wrap;gap:14px 30px;align-items:flex-end;margin-bottom:12px}',
            '#cu-icra .i-dl-ipucu{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;font-size:12.5px;color:var(--i-soluk);margin:0 2px 8px}',
            // Kutu ekran yüksekliğiyle sınırlı ve iki yönde kayar: yatay kaydırma çubuğu 100 satırlık tablonun dibinde
        // kalıp görünmüyordu (kullanıcı bulgusu 23.11.2026). Başlık satırı kayarken üstte durur.
        '#cu-icra .i-dl-kutu{overflow:auto;max-height:calc(100vh - 150px);max-height:calc(100dvh - 150px);min-height:220px;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px}',
        '#cu-icra .i-dl-kutu thead th{position:sticky;top:0;z-index:2;background:var(--i-yuzey)}',
        '#cu-icra .i-liste-cubuk{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px;padding:8px 22px;border-bottom:1px solid var(--i-kenar);background:var(--i-yuzey)}',
        '#cu-icra .i-liste-cubuk.secili{background:var(--i-serit);box-shadow:inset 4px 0 0 var(--cu-vurgu,#4f6bed)}',
        '#cu-icra .i-liste-cubuk select{max-width:min(360px,60vw)}',
        // Açıklama yazısı sığmazsa kısalır (tamamı ipucunda); düğmeler alt satıra düşmez (1366 ekran, 1.12.2026).
        'html:not(.cu-dar) #cu-icra .i-liste-cubuk{flex-wrap:nowrap}',
        'html:not(.cu-dar) #cu-icra .i-liste-cubuk > .alt{flex:1 1 auto;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}',
        '#cu-icra .i-liste-cubuk > button{flex:none}',
        '#cu-icra .i-dl-kutu > table{border:0;border-radius:0;width:max-content;min-width:100%}',
        // Hücreler tek satır: tablo sütunları daraltıp satırları uzatmak yerine yana taşar, yatay çubukla kayar. Çubuk her
        // zaman görünür (kullanıcı isteği 23.11.2026: tablo daralıp sığdığı için çubuk hiç çıkmıyordu).
        '#cu-icra .i-dl-kutu{overflow-x:scroll;scrollbar-width:auto}',
        '#cu-icra .i-dl-kutu > table > thead > tr > th,#cu-icra .i-dl-kutu > table > tbody > tr > td{white-space:nowrap}',
        '#cu-icra .i-dl-kutu::-webkit-scrollbar{height:14px;width:12px}',
        '#cu-icra .i-dl-kutu::-webkit-scrollbar-thumb{background:var(--i-silik);border-radius:7px;border:3px solid var(--i-yuzey)}',
        '#cu-icra .i-dl-kutu::-webkit-scrollbar-track{background:var(--i-serit)}',
        // Tablo düzeni (1.12.2026, `tabloDuzeni`): sabit sütun genişliği + metin alt satıra; tutamak, taşıma, dondurma.
        '#cu-icra .i-tablo-cubuk{display:flex;align-items:center;gap:8px;margin:0 0 4px}',
        '#cu-icra .i-ust-kaydir{flex:1;min-width:0;overflow-x:auto;overflow-y:hidden;height:16px}',
        '#cu-icra .i-ust-kaydir > div{height:1px}',
        '#cu-icra .i-ust-kaydir::-webkit-scrollbar{height:12px}',
        '#cu-icra .i-ust-kaydir::-webkit-scrollbar-thumb{background:var(--i-silik);border-radius:6px;border:2px solid var(--i-zemin)}',
        '#cu-icra .i-ust-kaydir::-webkit-scrollbar-track{background:var(--i-serit);border-radius:6px}',
        // Yapışkan başlık ve dondurulan sütunlar için tablo taşmayı kesmemeli (genel tablo kuralında overflow:hidden).
        '#cu-icra .i-dl-kutu > table{overflow:visible}',
        '#cu-icra .i-dl-kutu > table.i-sar{table-layout:fixed;min-width:0}',
        '#cu-icra .i-dl-kutu > table.i-sar > thead > tr > th,#cu-icra .i-dl-kutu > table.i-sar > tbody > tr > td{white-space:normal;overflow-wrap:anywhere}',
        '#cu-icra table.i-sar td.tek,#cu-icra table.i-sar td.genis{white-space:normal;max-width:none;text-overflow:clip;overflow:visible}',
        '#cu-icra table.i-sar td.rol .rol-taraf{white-space:normal;max-width:none}',
        '#cu-icra table.i-sar .hz-kirp{white-space:normal;max-width:none;display:inline}',
        '#cu-icra .i-dl-kutu > table.i-sar > tbody > tr > td.say,#cu-icra .i-dl-kutu > table.i-sar > tbody > tr > td.sg{white-space:nowrap;overflow-wrap:normal}',
        '#cu-icra table.i-sar th > button{white-space:normal;text-align:left}',
        '#cu-icra .i-gizli{display:none!important}',
        '#cu-icra .i-dl-kutu th .i-sutun-tut{position:absolute;top:0;right:0;width:8px;height:100%;cursor:col-resize;z-index:5;touch-action:none}',
        '#cu-icra .i-dl-kutu th .i-sutun-tut:hover,#cu-icra .i-dl-kutu th.i-boyut .i-sutun-tut{background:var(--i-vurgu);opacity:.5}',
        '#cu-icra .i-dl-kutu th[draggable=true]{cursor:grab}',
        '#cu-icra .i-dl-kutu th.i-tasinan{opacity:.5}',
        '#cu-icra .i-dl-kutu th.i-tasima-hedef{box-shadow:inset 3px 0 0 var(--i-vurgu)}',
        '#cu-icra .i-dl-kutu th.i-tasima-hedef.sag{box-shadow:inset -3px 0 0 var(--i-vurgu)}',
        '#cu-icra .i-dl-kutu td.i-dondur{position:sticky;z-index:1;background:var(--i-yuzey)}',
        '#cu-icra .i-dl-kutu th.i-dondur{z-index:3}',
        // Sabit sütunların sınırı: ince çizgi + hafif gölge (kalın siyah çizgi gibi görünüyordu, 1.12.2026).
        '#cu-icra .i-dl-kutu .i-dondur-son{box-shadow:inset -1px 0 0 var(--i-kenar),3px 0 4px -3px rgba(0,0,0,.12)}',
        '#cu-icra .i-sutun-menu{position:absolute;z-index:30;width:300px;max-height:min(70vh,520px);overflow:auto;background:var(--i-yuzey);color:var(--i-yazi);border:1px solid var(--i-kenar);border-radius:10px;box-shadow:0 8px 24px rgba(0,0,0,.16);padding:10px 12px}',
        '#cu-icra .i-sutun-menu-bas{display:flex;justify-content:space-between;align-items:baseline;gap:8px;margin-bottom:6px}',
        '#cu-icra .i-sutun-satir{display:flex;align-items:center;gap:4px;padding:2px 0}',
        '#cu-icra .i-sutun-satir label{flex:1;display:flex;gap:6px;align-items:center;min-width:0;cursor:pointer}',
        '#cu-icra .i-sutun-satir label span{overflow-wrap:anywhere}',
        '#cu-icra .i-sutun-menu input{accent-color:var(--i-vurgu)}',
        '#cu-icra .i-sutun-satir .i-d{min-width:28px;padding:1px 6px}',
        '#cu-icra .i-sutun-menu-alt{display:flex;justify-content:space-between;gap:8px;margin-top:10px}',
            '#cu-icra table.dl{border:0;border-radius:0;min-width:1100px}',
            '#cu-icra table.dl th{padding:0;vertical-align:middle}',
            '#cu-icra table.dl th > button{width:100%;display:flex;align-items:center;gap:6px;background:none;border:0;padding:9px 10px;font-weight:600;font-size:12px;color:var(--i-soluk);cursor:pointer;text-align:left;white-space:nowrap}',
            '#cu-icra table.dl th > button:hover{color:var(--i-yazi);background:color-mix(in srgb,var(--i-kenar) 35%,transparent)}',
            '#cu-icra table.dl th > button.dolu{color:var(--i-vurgu-koyu)}',
            '#cu-icra table.dl th > button .ok{color:var(--i-vurgu-koyu)}',
            '#cu-icra table.dl th > button svg{margin-left:auto;flex:none;opacity:.7}',
            '#cu-icra table.dl th > button .nokta{width:6px;height:6px;border-radius:50%;background:var(--i-vurgu);flex:none}',
            '#cu-icra table.dl td{vertical-align:middle;padding:10px}',
            '#cu-icra table.dl td.tek{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:220px}',
            '#cu-icra table.dl td.say{font-variant-numeric:tabular-nums;white-space:nowrap}',
            '#cu-icra .i-2s{display:flex;align-items:baseline;gap:6px;min-width:0}',
            '#cu-icra .i-2s .ad{display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;white-space:normal;overflow-wrap:anywhere;min-width:0}',
            '#cu-icra .i-2s .fazla{flex:none;margin-left:0!important}',
            // Telefondaki kart görünümünde ad etiketin yanında, satır içinde ve tam (kartta yer var)
            'html.cu-dar #cu-icra .i-2s,html.cu-dar #cu-icra .i-2s .ad{display:inline}',
            'html.cu-dar #cu-icra .i-2s .fazla{margin-left:6px!important}',
            // Boş liste / yönlendirme mesajı (tüm sütunlara yayılan tek hücre) satıra sarılır; telefonda tablo ekrandan
            // geniş olduğundan mesaj görünen genişlikte, solda sabit kalır (uç veri sınaması 01.12.2026: metin kesiliyordu).
            '#cu-icra td.silik[colspan]{white-space:normal!important;overflow-wrap:anywhere}',
            'html.cu-dar #cu-icra td.silik[colspan]{display:block;position:sticky;left:0;width:calc(100vw - 48px);box-sizing:border-box}',
            '#cu-icra table.dl td.rol .rol-taraf{font-size:12.5px;color:var(--i-soluk);margin-top:3px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:260px}',
            '#cu-icra table.dl .fazla{display:inline-block;margin-left:6px;font-size:12px;color:var(--i-soluk);background:var(--i-serit);border:1px solid var(--i-kenar);border-radius:6px;padding:0 6px}',
            '#cu-icra .i-dlp{position:fixed;z-index:6;width:300px;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;box-shadow:0 10px 28px rgba(0,0,0,.18);padding:12px;display:flex;flex-direction:column;gap:10px;font-size:13px}',
            '#cu-icra .i-dlp input[type=text]{width:100%}',
            '#cu-icra .i-dlp input[type=checkbox]{accent-color:var(--i-vurgu)}',
            '#cu-icra .i-dlp .sirala{display:flex;gap:6px}#cu-icra .i-dlp .sirala .i-d{flex:1;padding:5px 8px;font-size:12.5px}',
            '#cu-icra .i-dlp .sirala .i-d.on{border-color:var(--i-vurgu);color:var(--i-vurgu-koyu);font-weight:600}',
            '#cu-icra .i-dlp .liste{max-height:260px;overflow:auto;border-top:1px solid var(--i-kenar);padding-top:6px;display:flex;flex-direction:column}',
            '#cu-icra .i-dlp label{display:flex;align-items:center;gap:8px;padding:5px 6px;border-radius:7px;cursor:pointer}',
            '#cu-icra .i-dlp label:hover{background:var(--i-vurgu-zemin)}',
            '#cu-icra .i-dlp label .ad{flex:1;min-width:0}#cu-icra .i-dlp label .adet{color:var(--i-silik);font-size:12px}',
            '#cu-icra .i-dlp label.grup{font-weight:500}#cu-icra .i-dlp label.pasif{opacity:.5;cursor:default}',
            '#cu-icra .i-dlp .ayrac{border-top:1px solid var(--i-kenar);margin:4px 0}',
            '#cu-icra .i-dlp .alt-cubuk{display:flex;justify-content:space-between;align-items:center;border-top:1px solid var(--i-kenar);padding-top:10px}',
            '#cu-icra .i-dlp .yok{padding:6px;color:var(--i-silik)}',
            // Yıl / ay ızgarası, süzgeç sırası penceresi, konan süzgeç etiketleri (21.11.2026)
            '#cu-icra .i-dlp.i-dlp-genis{width:360px}',
            '#cu-icra .i-dlp .bolum{display:flex;flex-direction:column;gap:6px}',
            '#cu-icra .i-dlp .bolum > b{font-size:12px;font-weight:600;color:var(--i-soluk)}',
            '#cu-icra .i-dlp .izgara{display:flex;flex-wrap:wrap;gap:4px}',
            '#cu-icra .i-dlp .izgara .i-d{display:inline-flex;align-items:baseline;gap:5px;padding:4px 9px}',
            '#cu-icra .i-dlp .izgara .i-d small{font-size:11px;color:var(--i-silik)}',
            '#cu-icra .i-dlp .izgara .i-d.on{border-color:var(--i-vurgu);background:var(--i-vurgu-zemin);color:var(--i-vurgu-koyu);font-weight:600}',
            '#cu-icra .i-dlp .izgara .i-d.on small{color:inherit}',
            '#cu-icra .i-dlp .izgara .i-d.bos:not(.on){opacity:.5}',
            '#cu-icra .i-dlp .sira{display:flex;flex-direction:column;gap:4px;border-top:1px solid var(--i-kenar);padding-top:8px}',
            '#cu-icra .i-dlp .sira .sat{display:flex;align-items:center;gap:6px;padding:6px 6px;border:1px solid var(--i-kenar);border-radius:8px;background:var(--i-yuzey)}',
            '#cu-icra .i-dlp .sira .sat[draggable=true]{cursor:grab}',
            '#cu-icra .i-dlp .sira .sat.sabit{background:var(--i-serit)}',
            '#cu-icra .i-dlp .sira .sat.tasiniyor{opacity:.45}',
            '#cu-icra .i-dlp .sira .sat.hedef{border-color:var(--i-vurgu);box-shadow:inset 0 2px 0 var(--i-vurgu)}',
            '#cu-icra .i-dlp .sira .tut{color:var(--i-silik);letter-spacing:-2px;width:14px;flex:none;text-align:center}',
            '#cu-icra .i-dlp .sira .no{color:var(--i-soluk);font-variant-numeric:tabular-nums;flex:none}',
            '#cu-icra .i-dlp .sira .ad{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}',
            '#cu-icra .i-dlp .sira .ad b{font-weight:600}',
            '#cu-icra .i-dlp .sira button{border:0;background:none;color:var(--i-soluk);cursor:pointer;padding:2px 5px;border-radius:5px;flex:none}',
            '#cu-icra .i-dlp .sira button:hover:not(:disabled){background:var(--i-vurgu-zemin);color:var(--i-vurgu-koyu)}',
            '#cu-icra .i-dlp .sira button:disabled{opacity:.3;cursor:default}',
            '#cu-icra .i-dl-tarih .i-dl-yilay{display:inline-flex;align-items:center;gap:6px;max-width:260px}',
            '#cu-icra .i-dl-tarih .i-dl-yilay span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}',
            '#cu-icra .i-d.dolu{border-color:var(--i-vurgu);color:var(--i-vurgu-koyu)}',
            // Sorgu sekmesi (28.11.2026): daire kümesi düğmeleri, sorgu hücreleri, durum hapı. Renkler temanın durum
            // renklerinden (tema.css --cu-d-*).
            '#cu-icra .sg-kume{display:flex;gap:6px;align-items:center;flex-wrap:wrap}',
            '#cu-icra .sg-kume > span{font-size:12.5px;color:var(--i-soluk)}',
            '#cu-icra .sg-kume .i-d.on{border-color:var(--i-vurgu);background:var(--i-vurgu-zemin);color:var(--i-vurgu-yazi);font-weight:600}',
            '#cu-icra table.dl td.sg{text-align:center;white-space:nowrap;font-variant-numeric:tabular-nums}',
            // Sekiz sorgu sütunu dar tutulur (tablo 1400 px'e sığsın); daire ve alacaklı sütunları bu tabloda daha kısa kesilir.
            '#cu-icra table.sgt th.sg,#cu-icra table.sgt td.sg{padding-left:6px;padding-right:6px}',
            '#cu-icra table.sgt th.sg button{justify-content:center;gap:3px}',
            '#cu-icra table.sgt td.tek{max-width:170px}',
            '#cu-icra .sg-h{display:inline-block;border-radius:6px;padding:1px 7px}',
            '#cu-icra .sg-h.var{background:var(--cu-d-iyi-zemin,#e2eee3);color:var(--cu-d-iyi-yazi,#2d6236);font-weight:600}',
            // "yok" bilgidir (sorgulandı, kayıt yok): seçili satır zemininde de okunmalı; soluk ton 4.5'in altında kalıyordu.
            '#cu-icra .sg-h.yok{color:var(--cu-d-notr-yazi,var(--i-yazi))}',
            '#cu-icra .sg-h.engel{background:var(--cu-d-kritik-zemin,#f5dddd);color:var(--cu-d-kritik-yazi,#8c2c2c);font-size:12px}',
            '#cu-icra .sg-yas{display:block;font-size:11px;color:var(--cu-d-uyari-yazi,#735507)}',
            '#cu-icra .sg-hap{display:inline-block;border-radius:999px;padding:2px 10px;font-size:12px;font-weight:600;white-space:nowrap}',
            // Toplu sorgu sırası: hücrede "sırada" işareti, seçim sütunu, "Sorgula…" ve "Sıra" kutuları.
            '#cu-icra .sg-h.sira{background:var(--cu-d-mor-zemin,#e9e3f4);color:var(--cu-d-mor-yazi,#54398c);font-size:12px}',
            '#cu-icra .sg-sira{display:block;font-size:11px;color:var(--cu-d-mor-yazi,#54398c)}',
            '#cu-icra table.dl tbody.sec .sg-sira{color:inherit}',
            '#cu-icra table.sgt th.sec,#cu-icra table.sgt td.sec{width:30px;padding-left:10px;padding-right:2px;text-align:center}',
            '#cu-icra table.sgt td.sec input,#cu-icra table.sgt th.sec input{margin:0;vertical-align:middle;cursor:pointer}',
            '#cu-icra .sg-eylem{display:flex;gap:6px;align-items:center;flex-wrap:wrap}',
            '#cu-icra .sg-kutu{background:var(--i-yuzey);border:1px solid var(--i-vurgu);border-radius:12px;padding:12px 14px;margin-bottom:12px}',
            '#cu-icra .sg-kutu details summary{cursor:pointer;color:var(--i-soluk);font-size:12.5px;margin-top:6px}',
            '#cu-icra .sg-turler{display:grid;grid-template-columns:repeat(auto-fill,minmax(230px,1fr));gap:6px 14px;margin:8px 0}',
            '#cu-icra .sg-turler label,#cu-icra .sg-secenek{display:flex;gap:7px;align-items:flex-start;cursor:pointer}',
            '#cu-icra .sg-turler input,#cu-icra .sg-secenek input{margin-top:3px}',
            '#cu-icra .sg-kutu input[type=checkbox],#cu-icra table.sgt .sec input{accent-color:var(--i-vurgu)}',
            '#cu-icra .sg-kutu > .i-gt-not{margin-top:6px}',
            '#cu-icra .sg-turler small,#cu-icra .sg-secenek small{display:block;color:var(--i-soluk);font-size:12px}',
            '#cu-icra .sg-sgk-alt{grid-column:1/-1;display:flex;flex-wrap:wrap;gap:4px 14px;margin:0 0 4px 22px;padding:6px 10px;border-left:2px solid var(--i-kenar)}',
            '#cu-icra .sg-sgk-alt label{font-size:12.5px;align-items:center}',
            '#cu-icra .sg-tahmin{background:var(--i-serit);border-radius:9px;padding:9px 12px;margin:8px 0;display:flex;flex-direction:column;gap:3px;font-variant-numeric:tabular-nums}',
            '#cu-icra .sg-tahmin b{font-weight:600}',
            // Şerit zemininde soluk yazı "uyap" temasında 4,2'ye düşüyordu (karşıtlık taraması 28.11.2026): not da asıl yazı renginde.
            '#cu-icra .sg-tahmin .i-gt-not{color:var(--i-yazi)}',
            'html.cu-mobil #cu-icra table.dl td[data-s=sec]{order:-3;flex:0 0 auto}',
            // Seçim hücresinin adı yoktur: telefon kartında başına ": " yazılmaz (genel kural bu satırdan sonra gelir; daha özgül seçici kazanır).
            'html.cu-mobil #cu-icra table.dl tbody td[data-s=sec]::before{content:none}',
            // Alt sekmeler ("Tümü" + tür başına liste) ve tür listesinin satırları.
            '#cu-icra .sg-alt{display:flex;gap:6px;flex-wrap:wrap;align-items:center;margin-bottom:12px}',
            '#cu-icra .sg-alt .i-d{display:inline-flex;gap:6px;align-items:baseline}',
            '#cu-icra .sg-alt .i-d.on{border-color:var(--i-vurgu);background:var(--i-vurgu-zemin);color:var(--i-vurgu-yazi);font-weight:600}',
            '#cu-icra .sg-alt .i-d small{font-size:11.5px;color:var(--i-soluk);font-variant-numeric:tabular-nums}',
            '#cu-icra .sg-alt .i-d.on small{color:inherit}',
            'html.cu-mobil #cu-icra .sg-alt{flex-wrap:nowrap;overflow-x:auto;scrollbar-width:none}',
            'html.cu-mobil #cu-icra .sg-alt .i-d{flex:none}',
            '#cu-icra table.sgt td.tekrar{color:var(--i-soluk)}',
            // Seçili dosyanın (vurgulu zemin) yinelenen hücreleri soluk kalırsa karşıtlık 4'ün altına iner (tarama 29.11.2026).
            '#cu-icra table.sgt tbody.sec td.tekrar{color:inherit}',
            '#cu-icra table.sgt td.genis{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:340px}',
            '#cu-icra table.sgt td.ana-kayit{font-weight:600}',
            // Haciz sekmesi: adım hücrelerinin tonu (karar, işlem, sonuç) ve dosyaya istek atılmayacağını gösteren işaret.
            '#cu-icra .hz-adim.iyi{color:var(--cu-d-iyi-yazi,#2d6236);font-weight:600}',
            '#cu-icra .hz-adim.kritik{color:var(--cu-d-kritik-yazi,#8c2c2c);font-weight:600}',
            '#cu-icra .hz-adim.bekle,#cu-icra .hz-adim.uyari{color:var(--cu-d-uyari-yazi,#735507)}',
            // Dosya kartı → Haciz: adım kartları.
            '#cu-icra .hz-kart{margin-bottom:10px;padding-left:14px}',
            '#cu-icra .hz-kart.odak{outline:2px solid var(--i-vurgu);outline-offset:-1px}',
            '#cu-icra .hz-kart-bas{display:flex;gap:8px;align-items:flex-start;justify-content:space-between;margin-bottom:6px}',
            // Açılır kapanır kart (katla): özet satırında ok, başlık ve kısa özet; kapalıyken kartın alt boşluğu yok.
            '#cu-icra details.cu-katla>summary{list-style:none;cursor:pointer;display:grid;grid-template-columns:14px minmax(0,1fr);column-gap:6px;align-items:start}',
            '#cu-icra details.cu-katla>summary::-webkit-details-marker{display:none}',
            '#cu-icra details.cu-katla>summary::before{content:"▸";grid-row:1 / span 2;color:var(--i-soluk);font-size:12px;line-height:20px}',
            '#cu-icra details.cu-katla[open]>summary::before{content:"▾"}',
            '#cu-icra details.cu-katla>summary>*{grid-column:2}',
            '#cu-icra details.cu-katla:not([open])>summary>.hz-kart-bas,#cu-icra details.cu-katla:not([open])>summary>.ad{margin-bottom:0}',
            '#cu-icra details.cu-katla>summary .cu-katla-ozet{display:block;margin-top:2px}',
            '#cu-icra details.cu-katla[open]>summary .cu-katla-ozet{display:none}',
            '#cu-icra details.cu-katla>summary:focus-visible{outline:2px solid var(--i-vurgu);outline-offset:2px;border-radius:4px}',
            '#cu-icra .cu-katla-hepsi{display:block;margin:0 0 8px auto}',
            // Ne yapılacak → Yapılacaklar: madde = renk şeridi + başlık / açıklama + tek düğme.
            '#cu-dp .dp-yp{display:flex;gap:12px;align-items:center;justify-content:space-between;padding:8px 10px 8px 13px;border-radius:8px;background:var(--i-serit);margin-bottom:6px}',
            '#cu-dp .dp-yp-metin{min-width:0}',
            // Banka haczi plan kutusu: onay kutulu banka listesi.
            '#cu-dp .dp-banka-plan{margin:0 0 12px}',
            '#cu-dp .dp-banka-liste{display:flex;flex-direction:column;gap:4px;margin-top:8px}',
            '#cu-dp .dp-banka-satir{display:flex;align-items:center;gap:8px;cursor:pointer}',
            '#cu-dp .dp-banka-satir input{margin:0}',
            // Talep gönder / Ödeme kartları.
            '#cu-dp .dp-talep-ust{display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-bottom:8px}',
            '#cu-dp .dp-talep-ust input[type=search]{flex:1 1 180px;min-width:0}',
            '#cu-dp .dp-talep-liste{display:flex;flex-direction:column;gap:4px;max-height:340px;overflow:auto;overscroll-behavior:contain}',
            '#cu-dp .dp-talep-satir{display:flex;gap:12px;align-items:center;justify-content:space-between;padding:6px 8px;border-radius:8px;background:var(--i-serit)}',
            '#cu-dp .dp-talep-satir > :last-child{flex:none}',
            '#cu-dp .dp-talep-form{padding:8px 10px;border:1px solid var(--i-kenar);border-radius:8px;display:flex;flex-direction:column;gap:6px}',
            '#cu-dp .dp-talep-alan{display:flex;flex-direction:column;gap:2px}',
            '#cu-dp .dp-talep-sepet{margin-top:10px}',
            '#cu-dp .dp-odeme-satir{align-items:flex-start;padding:4px 0}',
            'html.cu-dar #cu-dp .dp-talep-satir{flex-direction:column;align-items:stretch}',
            '#cu-dp .dp-yp > :last-child{flex:none}',
            'html.cu-dar #cu-dp .dp-yp{flex-direction:column;align-items:stretch}',
            '#cu-icra .hz-kart-bas > b{overflow-wrap:anywhere}',
            '#cu-icra .hz-kart-bas .sg-hap{flex:none}',
            '#cu-icra .hz-kart .sat b{overflow-wrap:anywhere;text-align:right}',
            '#cu-icra .hz-gerekce{font-size:12.5px;margin:2px 0 6px;overflow-wrap:anywhere}',
            '#cu-icra .hz-alt-baslik{font-size:12px;font-weight:600;color:var(--i-soluk);margin:8px 0 3px}',
            '#cu-icra .hz-evraklar{margin:0;padding-left:16px;font-size:12.5px}',
            '#cu-icra .hz-tebler{list-style:none;margin:0;padding:0;font-size:12.5px}',
            '#cu-icra .hz-tebler li{padding:4px 0;border-top:1px solid var(--i-kenar)}',
            '#cu-icra .hz-muhatap{overflow-wrap:anywhere}',
            '#cu-icra .hz-katli summary{cursor:pointer;font-size:12.5px;color:var(--i-soluk);padding:4px 0;border-top:1px solid var(--i-kenar)}',
            // Araç / taşınmaz kartı: haciz geçmişi (en yeni üstte); eski haciz "Yenilendi" (düşmüş yazılmaz).
            '#cu-icra .hz-bolum{font-size:13px;font-weight:600;margin:4px 0 8px}',
            '#cu-icra .hz-varlik > div > details{overflow-x:auto}',
            '#cu-icra .hz-gecmis{list-style:none;margin:0;padding:0;font-size:12.5px}',
            '#cu-icra .hz-gecmis > li{padding:5px 0;border-top:1px solid var(--i-kenar)}',
            '#cu-icra .hz-gecmis .ust{display:flex;gap:8px;align-items:baseline;flex-wrap:wrap}',
            '#cu-icra .hz-gecmis .sg-hap{font-size:11.5px}',
            '#cu-icra .hz-gecmis details summary{cursor:pointer;color:var(--i-soluk);margin-top:2px}',
            '#cu-icra .hz-gecmis details .hz-kart{margin:6px 0 2px;box-shadow:none!important;padding-left:8px}',
            '#cu-icra table.dl tbody.sec .hz-adim{color:inherit}',
            // Üç geniş sütun (konu, işlem, sonuç) yan yana: tablo ekrana sığsın diye dar tutulur; tam metin ipucunda.
            '#cu-icra table.hz .hz-kirp{display:inline-block;vertical-align:bottom;max-width:140px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}',
            '#cu-icra table.hz td.hz-genis .hz-kirp{max-width:215px}',
            '#cu-icra table.hz .dno.hz-kirp{max-width:112px}',
            '#cu-icra table.hz td.sec{padding-left:12px}',
            // Sıkı yerleşim (1366×768): görünüm düğmeleri araç satırında; kartlar ve satır araları dar.
            '#cu-icra .i-arac .hz-gorunum{margin-bottom:0}',
            '#cu-icra .hz-kartlar{margin-bottom:10px}',
            '#cu-icra .hz-suzgec{margin:0 0 8px}',
            '#cu-icra .hz-secim .i-dl-sayi{margin-right:6px}',
            // "istek atılmaz" işareti dosya numarasının altında durur (yanında dursa sütunu bütün satırlarda genişletirdi).
            '#cu-icra .hz-istek{display:block;width:max-content;margin-top:2px;font-size:11px;border:1px solid var(--i-kenar-koyu,var(--i-kenar));border-radius:6px;padding:0 5px;white-space:nowrap}',
            '#cu-icra table.sgt td.say .sg-yas,#cu-icra table.sgt td.say .sg-sira{display:inline;margin-left:6px}',
            '#cu-icra .i-dl-suzgec-sag{margin-left:auto;display:flex;align-items:center;gap:14px}',
            '#cu-icra .i-dl-suzgec-sag .i-d{display:inline-flex;align-items:center;gap:6px}',
            '#cu-icra .i-dl-secili{margin:-4px 0 10px}',
            '#cu-icra .i-dl-secili .et{padding:0;gap:0;cursor:default}',
            '#cu-icra .i-dl-secili .et button{border:0;background:none;color:inherit;cursor:pointer;font:inherit}',
            '#cu-icra .i-dl-secili .et-ad{display:inline-flex;gap:6px;align-items:center;padding:3px 4px 3px 11px;min-width:0}',
            '#cu-icra .i-dl-secili .et-ad b{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:280px}',
            '#cu-icra .i-dl-secili .et-x{opacity:.7;padding:3px 9px 3px 5px}#cu-icra .i-dl-secili .et-x:hover{opacity:1}',
            '#cu-icra .i-gt-secenek{display:flex;align-items:center;justify-content:space-between;gap:14px;padding:8px 10px;border:1px solid var(--i-kenar);border-radius:9px;margin-bottom:6px;background:var(--i-yuzey)}',
            '#cu-icra .i-gt-secenek .i-d{flex:none;white-space:nowrap}',
            // Dar ekran: liste satırları kart gibi, panel tam sayfa.
            'html.cu-dar #cu-icra .i-bas,html.cu-dar #cu-icra .i-sekmeler{padding-left:12px;padding-right:12px}',
            'html.cu-dar #cu-icra .i-ana{padding:12px}',
            'html.cu-dar #cu-icra .i-bas{gap:4px 10px;padding-top:10px}',
            'html.cu-dar #cu-icra .i-bas h1{font-size:17px}',
            'html.cu-dar #cu-icra .i-durum{order:3;flex-basis:100%}',
            'html.cu-dar #cu-icra input[type=search]{flex:1 1 100%;max-width:none}',
            'html.cu-dar #cu-icra .i-panel{position:absolute;inset:0;width:auto;border-left:0;z-index:2}',
            'html.cu-dar #cu-icra .i-iki{grid-template-columns:1fr}',
            'html.cu-dar #cu-icra table.liste thead{display:none}',
            'html.cu-dar #cu-icra table.liste tbody{display:block;border-top:1px solid var(--i-kenar);padding:6px 0}',
            'html.cu-dar #cu-icra table.liste tbody:first-of-type{border-top:0}',
            // Dar ekranda hücreler alt alta: Kesinleşme kendi tebligatının altında kalır (geniş tabloda borçludan sonra).
            'html.cu-dar #cu-icra table.liste tr{display:flex;flex-direction:column}',
            'html.cu-dar #cu-icra table.liste td.kes{order:9}',
            'html.cu-dar #cu-icra table.liste td{display:block;border:0!important;padding:2px 12px}',
            'html.cu-dar #cu-icra table.liste td.tb{margin-left:12px;padding-left:10px;border-left:2px solid var(--i-kenar)!important}',
            'html.cu-dar #cu-icra table.liste td.tb.tb0{margin-top:8px}',
            // ── Telefon (2026-11-23, kullanıcı bulgusu: dosya kartı üstteki bantların altında ~260 px'e, yatıkta 80 px'e
            // sıkışıyordu; işlem yapılamıyordu). Dosya kartı tam ekran ve bütünüyle kayar; başlık ince, sekmeler tek satır,
            // dosya listesi bandı tek satır ("⋯" ile açılır); araçlar ve süzgeçler "Araçlar" düğmesinin arkasında; liste
            // kayınca başlık ve liste bandı gizlenir; Dosya Listesi / Kesinleştirme tabloları kart olur.
            '#cu-icra .m-goster,#cu-icra .m-ac,#cu-icra .i-liste-dahasi{display:none}',
            'html.cu-dar #cu-icra .i-panel{position:fixed;top:var(--cu-nav-yuk,60px);bottom:var(--cu-cubuk-yuk,44px);left:0;right:0;z-index:5;display:block;overflow-y:auto;overscroll-behavior:contain}',
            'html.cu-dar #cu-icra .i-panel .p-ic{overflow:visible}',
            'html.cu-dar #cu-icra .i-panel .p-sekmeler{position:sticky;top:0;z-index:1;background:var(--i-yuzey)}',
            '#cu-icra .i-panel .p-sekmeler{padding:0 0 0 18px;margin:0}',
            'html.cu-mobil #cu-icra .i-panel .p-bas{padding:10px 12px 0}',
            'html.cu-mobil #cu-icra .i-panel .p-sekmeler{padding-left:4px}',
            'html.cu-mobil #cu-icra .i-panel .p-ic{padding:10px 12px 14px}',
            'html.cu-mobil #cu-icra .i-panel .i-rozet{margin:6px 0 8px}',
            'html.cu-mobil #cu-icra .m-gizle{display:none}',
            'html.cu-mobil #cu-icra .m-goster{display:inline}',
            'html.cu-mobil #cu-icra .i-bas{padding:6px 12px 4px;gap:8px;flex-wrap:nowrap}',
            'html.cu-mobil #cu-icra .i-bas h1{font-size:16px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}',
            'html.cu-mobil #cu-icra .i-bas .i-durum{display:none}',
            'html.cu-mobil #cu-icra .i-bas .i-d{padding:4px 10px;min-width:34px}',
            'html.cu-dar #cu-icra .i-sekmeler{flex-wrap:nowrap;overflow-x:auto;scrollbar-width:none}',
            'html.cu-dar #cu-icra .i-sekmeler::-webkit-scrollbar{display:none}',
            'html.cu-dar #cu-icra .i-sekmeler button{white-space:nowrap;flex:none}',
            'html.cu-mobil #cu-icra .i-sekmeler{padding-top:0}',
            'html.cu-mobil #cu-icra .i-sekmeler button{padding:8px 10px}',
            'html.cu-mobil #cu-icra .i-liste-cubuk{padding:6px 12px;flex-wrap:nowrap;gap:8px}',
            'html.cu-mobil #cu-icra .i-liste-cubuk select{flex:1;max-width:none}',
            'html.cu-mobil #cu-icra .i-liste-dahasi{display:inline-block;flex:none}',
            'html.cu-mobil #cu-icra .i-liste-cubuk:not(.acik) > :not(select):not(.i-liste-dahasi){display:none}',
            'html.cu-mobil #cu-icra .i-liste-cubuk.acik{flex-wrap:wrap}',
            'html.cu-mobil #cu-icra.kaydi > .i-bas,html.cu-mobil #cu-icra.kaydi > #cu-icra-liste{display:none}',
            'html.cu-mobil #cu-icra .m-ac{display:inline-block}',
            'html.cu-mobil #cu-icra .i-ana:not(.m-acik) .m-ek{display:none!important}',
            'html.cu-mobil #cu-icra .i-arac{gap:8px;margin-bottom:10px}',
            'html.cu-mobil #cu-icra .i-arac input[type=search]{flex:1 1 150px}',
            'html.cu-mobil #cu-icra .i-arac .i-dl-sayi{flex:1}',
            'html.cu-mobil #cu-icra .i-asamalar{margin-bottom:10px}',
            'html.cu-mobil #cu-icra .i-dl-kutu{overflow:visible;max-height:none;min-height:0}',
            'html.cu-mobil #cu-icra table.dl{display:block;min-width:0;width:100%}',
            'html.cu-mobil #cu-icra table.dl thead{display:block;overflow-x:auto;scrollbar-width:none;border-bottom:1px solid var(--i-kenar)}',
            'html.cu-mobil #cu-icra table.dl thead tr{display:flex;flex-wrap:nowrap;gap:6px;padding:8px 10px}',
            'html.cu-mobil #cu-icra table.dl th{flex:none;border:0;background:none}',
            'html.cu-mobil #cu-icra table.dl th > button{width:auto;border:1px solid var(--i-kenar);border-radius:999px;padding:5px 10px;gap:5px}',
            'html.cu-mobil #cu-icra table.dl th > button svg{margin-left:0}',
            'html.cu-mobil #cu-icra table.dl tbody{display:block;border-top:1px solid var(--i-kenar)}',
            'html.cu-mobil #cu-icra table.dl tbody:first-of-type{border-top:0}',
            'html.cu-mobil #cu-icra table.dl tr{display:flex;flex-wrap:wrap;gap:2px 10px;padding:10px 12px}',
            'html.cu-mobil #cu-icra table.dl td{display:block;flex:1 1 100%;min-width:0;padding:0;border:0!important;max-width:none;font-size:13px}',
            'html.cu-mobil #cu-icra table.dl td[data-s]::before{content:attr(data-ad) ": ";color:var(--i-silik);font-size:12px}',
            'html.cu-mobil #cu-icra table.dl td[data-s=dosya_no]{order:-2;flex:1 1 auto;font-weight:600;font-size:14.5px}',
            'html.cu-mobil #cu-icra table.dl td[data-s=acilis]{order:-2;flex:0 0 auto;margin-left:auto;color:var(--i-soluk)}',
            'html.cu-mobil #cu-icra table.dl td[data-s=birim]{order:-1;color:var(--i-soluk)}',
            'html.cu-mobil #cu-icra table.dl td[data-s=dosya_no]::before,html.cu-mobil #cu-icra table.dl td[data-s=birim]::before,html.cu-mobil #cu-icra table.dl td[data-s=acilis]::before,html.cu-mobil #cu-icra table.dl td[data-s=grup]::before,html.cu-mobil #cu-icra table.dl td[data-s=asama]::before{content:none}',
            'html.cu-mobil #cu-icra table.dl td.bos{display:none}',
            // Satır seçimi kartın başında (1.12.2026); Tebligatlar da kart görünümünde.
            'html.cu-mobil #cu-icra table.dl td.sec{order:-3;flex:0 0 auto}',
            'html.cu-mobil #cu-icra table.dl td.sec::before,html.cu-mobil #cu-icra td.sec::before{content:none!important}',
            'html.cu-mobil #cu-icra table.dl th.sec{display:none}',
            'html.cu-mobil #cu-icra table.teb{display:block;width:100%;min-width:0}',
            'html.cu-mobil #cu-icra table.teb thead{display:none}',
            'html.cu-mobil #cu-icra table.teb tbody{display:block;border-top:1px solid var(--i-kenar)}',
            'html.cu-mobil #cu-icra table.teb tr{display:flex;flex-wrap:wrap;gap:2px 10px;padding:8px 12px}',
            'html.cu-mobil #cu-icra table.teb td{display:block;flex:1 1 100%;min-width:0;padding:0;border:0!important;font-size:13px;white-space:normal}',
            'html.cu-mobil #cu-icra table.teb td[data-ad]::before{content:attr(data-ad) ": ";color:var(--i-silik);font-size:12px}',
            'html.cu-mobil #cu-icra table.teb td:first-child{order:-3;flex:0 0 auto}',
            'html.cu-mobil #cu-icra table.teb td:empty,html.cu-mobil #cu-icra table.teb tr.ek td.tekrar{display:none}',
            'html.cu-mobil #cu-icra .i-tablo-cubuk{margin:4px 0}',
            'html.cu-mobil #cu-icra table.dl td.tek,html.cu-mobil #cu-icra table.dl td.genis,html.cu-mobil #cu-icra table.dl td.rol .rol-taraf{white-space:normal;overflow:visible;text-overflow:clip;max-width:none;overflow-wrap:anywhere}',
            'html.cu-mobil #cu-icra table.hz .hz-kirp{white-space:normal;max-width:none;display:inline}',
            'html.cu-mobil #cu-icra .i-ana > .i-gruplar{flex-wrap:nowrap;overflow-x:auto;scrollbar-width:none;margin:0 -12px 8px;padding:0 12px}',
            'html.cu-mobil #cu-icra .i-ana > .i-gruplar .i-grup{flex:none;white-space:nowrap}',
            'html.cu-mobil #cu-icra .i-secim > span.alt:not(.i-secim-sayi){display:none}',
            'html.cu-dar #cu-icra table.liste{display:block;width:100%;min-width:0}',
            'html.cu-dar #cu-icra table.liste td{white-space:normal;overflow-wrap:anywhere;min-width:0}',
            // Sayfa zemininde duran soluk yazılar (en sonda: öğelerin kendi renk kurallarından sonra gelmeli).
            '#cu-icra .i-durum,#cu-icra .i-sayfa,#cu-icra .i-dl-ipucu,#cu-icra .i-dl-sayi,#cu-icra .i-dl-sayi .alt,#cu-icra .i-ana > .alt,#cu-icra .i-ana > .i-secim .alt,#cu-icra .i-ana > .i-arac .alt{color:var(--i-soluk-z)}',
        ].join('\n');
        document.head.appendChild(e('style', { id: 'cu-icra-stil', metin: css }));
    }

    // ── Durum ──
    const d = {
        sekme: 'dosyalar', filtre: { q: '', asama: '', durum: 'acik', sayfa: 1, kesinlesme: '', tur: '', teblig: '', mazbata: '',
                                  birim: '', dosya_no: '', alacakli: '', borclu: '', yil: '', dosya_tur: '', acilis_bas: '', acilis_son: '' },
        ozet: null, liste: null, secili: null, panelSekme: 'borclular', hata: '',
        bag: { durum: 'bekliyor', liste: null },         // Dosya Bağları sekmesi (icra_bag, 28.11.2026)
        kutu: null, kutuMetin: '', kutuYazildi: false,   // açık başlık kutusu (anahtar), içindeki yazı
        tumTebligat: {},                                 // bag → true: borçlunun bütün tebligatları açık
        secListe: (function() { try { const v = parseInt(localStorage.getItem('cu-icra-dosya-listesi'), 10); return v > 0 ? v : null; } catch (x) { return null; } })(),
        listeler: null,                                  // dosya listeleri (sunucudan; seçili liste bütün dosya sekmelerinde ortak)
        gt: null, gtAcik: false,                         // UYAP'tan güncelleme: son tarama, panel açık mı
        gtForm: { ptt: true, banka_cevabi: false, konu: false, kesinlesme: true },                       // toplu tarama seçenekleri (yeniden çizimde korunur)
        tebPlan: null,                               // "Tebligatları UYAP'tan al…" plan kutusu (tebPlanAc)
        // Seçili dosyalar (veritabanı kimliği). Süzgeç değişince korunur; ana ekran düğmeleri seçim varsa yalnız bunlara işler.
        secim: new Set()
    };
    let kok = null, govde = null, araZaman = null, kutuZaman = null;
    // Başlık süzgeçleri. kodlu: değer sabit bir koddur (yalnız listeden seçilir); değilse yazıyla "içinde geçen" de süzülür.
    // baslik: sütun başlığının adı (kutunun adından farklıysa). Sıra = tablo sütunları (Takip aşaması 5. kutudan sonra).
    // Sütun sırası (kullanıcı isteği 19.11.2026): daire, dosya no, alacaklı, borçlu, kesinleşme, takip aşaması, tebligat …
    // Listeden seçimde "Tümünü seç" sonra bazılarını kaldırmak da olur: süzgeç "!" + hariç tutulanlar (19.11.2026).
    const SUZGEC = [
        { k: 'birim', ad: 'İcra dairesi', kodlu: false },
        { k: 'dosya_no', ad: 'Dosya no', kodlu: false },
        { k: 'alacakli', ad: 'Alacaklı', kodlu: false },
        { k: 'borclu', ad: 'Borçlu', kodlu: false },
        // Kesinleşme tebligat başınadır (ödeme emri: takip türünün süresi; 103 / kıymet takdiri: 7 gün; diğerlerinde yok).
        // Süzgeç borçlunun ödeme emri kesinleşmesine göre süzer.
        { k: 'kesinlesme', ad: 'Kesinleşme', kodlu: true },
        { k: 'tur', ad: 'Tebligat türü', kodlu: false },
        { k: 'teblig', ad: 'Tebliğ durumu', kodlu: false },
        { k: 'mazbata', ad: 'Mazbata', kodlu: true }
    ];
    // Tablo üstündeki künye kutuları (sütunu olmayanlar).
    const UST_SUZGEC = [
        { k: 'yil', ad: 'Dosya yılı', kodlu: true },
        { k: 'dosya_tur', ad: 'Dosya türü', kodlu: true }
    ];
    const TUM_SUZGEC = SUZGEC.concat(UST_SUZGEC);
    const DURUMLAR = [['acik', 'Açık dosyalar'], ['kapali', 'Kapalı dosyalar'], ['', 'Açık ve kapalı dosyalar']];
    function listeSorgusu() {
        const f = d.filtre;
        const s = { q: f.q, asama: f.asama, durum: f.durum, acilis_bas: f.acilis_bas, acilis_son: f.acilis_son,
                    sayfa: String(f.sayfa), boyut: '50' };
        TUM_SUZGEC.forEach(function(z) { s[z.k] = f[z.k]; });
        if (d.secListe) s.liste = String(d.secListe);
        return new URLSearchParams(s).toString();
    }
    const TEBLIGAT_GORUNEN = 3;                  // satırda ilk gösterilen tebligat sayısı (kalanı "+N tebligat daha")
    function trKucuk(x) {
        return String(x || '').replace(/İ/g, 'i').replace(/I/g, 'ı').toLowerCase()
            .replace(/ı/g, 'i').replace(/ş/g, 's').replace(/ğ/g, 'g').replace(/ü/g, 'u').replace(/ö/g, 'o').replace(/ç/g, 'c');
    }
    let gorunum = 'kapali';                     // 'kapali' | 'acik' | 'kucuk'
    const icradanAcilan = new Set();             // bu sayfadan "UYAP'ta aç" ile açılan dosya kartları (anahtar)
    function kartAcikMi() {
        return !!Array.from(document.querySelectorAll('.dosya-sorgula-popup .dx-popup-title'))
            .find(function(x) { return x.getClientRects().length > 0; });
    }
    function durumSakla() {
        try {
            if (gorunum === 'kapali') sessionStorage.removeItem(ACIK_ANAHTAR);
            else sessionStorage.setItem(ACIK_ANAHTAR, gorunum === 'acik' ? '1' : 'k');
        } catch (x) {}
    }

    // ── Menü girişi ──
    function menuGirisi() {
        const yan = document.getElementById('av-sidebar-wrapper');
        if (!yan || document.getElementById('cu-menu-icra')) return;
        const ust = yan.querySelector('.sidebar-top-part') || yan.firstElementChild || yan;
        const ul = e('ul', { id: 'cu-menu-icra', sinif: 'menu-list' + (gorunum === 'acik' ? ' on' : '') }, [
            e('li', { sinif: 'SidebarLink' }, [
                e('a', { href: '#', title: 'Büro veritabanındaki icra dosyalarının takip aşamaları, kesinleşme ve tebliğ durumları',
                         onclick: function(ev) { ev.preventDefault(); ac(true); } },
                  [e('span', { sinif: 'SidebarLabel', metin: 'İcra Takip Süreçleri' })])
            ])
        ]);
        ust.insertBefore(ul, ust.firstChild);
    }

    // ── Sayfa ──
    function yerlestir() {
        if (!kok) return;
        const ic = document.getElementById('page-content-wrapper');
        let sol = 0;
        if (ic && !dar()) sol = Math.max(0, Math.round(ic.getBoundingClientRect().left));
        if (kok.style.left !== sol + 'px') kok.style.left = sol + 'px';
    }

    // one: kullanıcı açtı (menü, görev çubuğu) → ekrandaki dosya kartı görev çubuğuna küçülür, sayfa görünsün.
    function ac(one) {
        stilKur();
        gorunum = 'acik';
        durumSakla();
        if (!kok) {
            kok = e('div', { id: 'cu-icra', role: 'region', 'aria-label': 'İcra Takip Süreçleri' });
            document.body.appendChild(kok);
            // Yeni çizilen tabloların düzeni (sütun genişliği, sırası, dondurma; `tabloDuzeni`).
            new MutationObserver(tablolariDuzenle).observe(kok, { childList: true, subtree: true });
            kok.addEventListener('scroll', mobilKaydirma, true);
            ciz();
            yukle();
            gtYokla(true);
        }
        digerSayfalariIndir();
        kok.style.display = '';
        // Dosya penceresi açıksa işler yeniden okunur (İş Listesi'nde değişmiş olabilir; yerel istek, UYAP'a gitmez).
        if (d.dp && d.dp.isler !== null) dpIslerAl(d.dp);
        if (one && kartAcikMi() && window.__cuGorunurKartiKucult) window.__cuGorunurKartiKucult();
        const m = document.getElementById('cu-menu-icra');
        if (m) m.classList.add('on');
        yerlestir();
        gorevGuncelle(true);
    }

    // Görev çubuğuna küçült: sayfa silinmez, yalnız gizlenir (durum yerinde kalır).
    // İş Listesi ile İcra Takip Süreçleri aynı alanı kaplayan iki ayrı pencere: aynı anda yalnız biri önde
    // durur. Biri açılınca öbürü görev çubuğuna iner (kullanıcı bildirimi 2026-11-23: İcra açıkken İş
    // Listesi'ne basınca İcra önde kalıyordu).
    const sayfalar = window.__cuSayfalar = window.__cuSayfalar || {};
    sayfalar['icra'] = function() { if (gorunum === 'acik') kucult(); };
    function digerSayfalariIndir() {
        Object.keys(sayfalar).forEach(function(k) { if (k !== 'icra') try { sayfalar[k](); } catch (x) {} });
    }
    function kucult() {
        if (gorunum === 'kapali') return;
        gorunum = 'kucuk';
        durumSakla();
        icradanAcilan.clear();                   // kullanıcı kendisi indirdi: kart kapanınca geri getirme
        if (kok) kok.style.display = 'none';
        const m = document.getElementById('cu-menu-icra');
        if (m) m.classList.remove('on');
        gorevGuncelle(true);
    }

    function kapat() {
        gorunum = 'kapali';
        d.dp = null;
        durumSakla();
        icradanAcilan.clear();
        if (kok) kok.remove();
        kok = null; govde = null;
        d.kutu = null; d.kutuMetin = ''; d.kutuYazildi = false;
        const m = document.getElementById('cu-menu-icra');
        if (m) m.classList.remove('on');
        gorevGuncelle(true);
    }

    // ── Görev çubuğu düğmesi ──
    // "on" (vurgulu): sayfa açık ve üstünde dosya kartı yok. Tıklama: öndeyse küçült, değilse öne getir.
    let gorevImza = null;
    function onde() { return gorunum === 'acik' && !kartAcikMi(); }
    // Dosya penceresi öndeyken icra düğmesi "öne getir" olur: pencere küçülür, liste görünür.
    function gorevTikla() { if (dpOnde()) { dpKucult(); return; } if (onde()) kucult(); else ac(true); }
    function gorevGuncelle(zorla) {
        if (!window.CU || !window.CU.gorev) return;
        const dpOn = dpOnde(), on = onde() && !dpOn;
        const imza = gorunum + '|' + on + '|' + (d.dp ? d.dp.id + ':' + d.dp.no + ':' + dpOn : '');
        if (!zorla && imza === gorevImza) return;
        gorevImza = imza;
        if (gorunum === 'kapali') { window.CU.gorev.ayarla([], 'icra'); return; }
        const l = [{
            kimlik: 'icra', ad: 'İcra Takip Süreçleri', ikon: '📋', on: on, kucuk: !on,
            tikla: gorevTikla, kapat: kapat,
            menu: function() { return [[[onde() ? 'Küçült' : 'Öne getir', gorevTikla]]]; },
        }];
        // Dosya penceresi: ayrı düğme (diğer pencereler gibi küçülür / öne gelir).
        if (d.dp) l.push({
            kimlik: 'icra-dp', ad: 'Dosya ' + (d.dp.no || ''), ikon: '🗂️', on: dpOn, kucuk: !dpOn,
            tikla: dpGorevTikla, kapat: dpKapat,
            menu: function() { return [[[dpOnde() ? 'Küçült' : 'Öne getir', dpGorevTikla], ['Kapat', dpKapat]]]; },
        });
        window.CU.gorev.ayarla(l, 'icra');
    }

    // [kod, ad, adım numarası, ipucu]
    const ANA_SEKMELER = [
        ['dosyalar', 'Dosya Listesi', '', 'Büroda kayıtlı bütün icra dosyaları'],
        ['tebligat', 'Tebligatlar', '1', '1. adım: ödeme emri ve öteki tebligatlar, tebliğ ve iade durumu'],
        ['kesin', 'Kesinleştirme', '2', '2. adım: tebliğ edilen borçlularda kesinleşme ve kesinleştirme talebi'],
        ['sorgu', 'Sorgu', '3', '3. adım: kesinleşen borçluların banka, araç, tapu, SGK… sorguları'],
        ['haciz', 'Haciz', '4', '4. adım: haciz talepleri, kararlar, süreler ve haciz konabilecek varlıklar'],
        ['talep', 'Taleplerim', '', 'Gönderilmiş talepler: tensibi beklenenler ve son günlerde sonuçlananlar; personel raporu ve Excel']];
    // Taleplerim ayrı sekme görünür ama Haciz sekmesinin liste altyapısını kullanır (d.sekme 'haciz', görünüm 'talep').
    function anaSekmeOn(k) {
        if (k === 'talep') return d.sekme === 'haciz' && d.hz.gorunum === 'talep';
        if (k === 'haciz') return d.sekme === 'haciz' && d.hz.gorunum !== 'talep';
        return d.sekme === k;
    }
    const DIGER_SEKMELER = [['surec', 'Süreçler'], ['bag', 'Dosya Bağları'], ['sure', 'Kesinleşme Süreleri'], ['tatil', 'Resmî Tatiller']];
    function sekmeAc(k) {
        digerMenuKapat(); dlKapat(); d.tebPlan = null;
        if (k === 'talep') { d.hz.gorunum = 'talep'; k = 'haciz'; }
        else if (k === 'haciz' && d.hz.gorunum === 'talep') d.hz.gorunum = 'bekleyen';
        d.sekme = k; kutuBirak(); ciz(); yukle();
    }
    let digerMenu = null;
    function digerMenuKapat() {
        if (!digerMenu) return;
        digerMenu.remove();
        digerMenu = null;
        document.removeEventListener('mousedown', digerDisTik, true);
        document.removeEventListener('keydown', digerTus, true);
        const b = kok && kok.querySelector('.i-sekmeler .i-diger');
        if (b) b.setAttribute('aria-expanded', 'false');
    }
    function digerDisTik(ev) { if (digerMenu && !digerMenu.contains(ev.target) && !ev.target.closest('.i-diger')) digerMenuKapat(); }
    function digerTus(ev) {
        if (!digerMenu) return;
        if (ev.key === 'Escape') { ev.stopPropagation(); const b = kok.querySelector('.i-sekmeler .i-diger'); digerMenuKapat(); if (b) b.focus(); return; }
        if (ev.key !== 'ArrowDown' && ev.key !== 'ArrowUp') return;
        ev.preventDefault();
        const l = Array.prototype.slice.call(digerMenu.querySelectorAll('button'));
        const i = l.indexOf(document.activeElement);
        l[(i + (ev.key === 'ArrowDown' ? 1 : l.length - 1)) % l.length].focus();
    }
    function digerMenuAc(dugme) {
        if (digerMenu) { digerMenuKapat(); return; }
        const r = dugme.getBoundingClientRect(), k = kok.getBoundingClientRect();
        digerMenu = e('div', { sinif: 'i-sekme-menu', role: 'menu', 'aria-label': 'Diğer sekmeler' }, DIGER_SEKMELER.map(function(s) {
            return e('button', { type: 'button', role: 'menuitem', sinif: d.sekme === s[0] ? 'on' : '', metin: s[1], onclick: function() { sekmeAc(s[0]); } });
        }));
        digerMenu.style.top = Math.round(r.bottom - k.top + 2) + 'px';
        digerMenu.style.left = Math.round(Math.max(8, Math.min(r.left - k.left, k.width - 230))) + 'px';
        kok.appendChild(digerMenu);
        dugme.setAttribute('aria-expanded', 'true');
        document.addEventListener('mousedown', digerDisTik, true);
        document.addEventListener('keydown', digerTus, true);
        const ilk = digerMenu.querySelector('button.on') || digerMenu.querySelector('button');
        if (ilk) ilk.focus();
    }
    // Ekran açıklaması (1.12.2026): uzun açıklamalar sayfada durmaz, "(?) Bu ekran hakkında" düğmesinin arkasındadır;
    // açık / kapalı tercihi hatırlanır. Kullanıcının bir şey yapması gereken uyarılar (`uyarilar`) her zaman görünür.
    const IPUCU_ANAHTARI = 'cu-icra-ipucu-acik';
    function ipucuAcikMi() { try { return localStorage.getItem(IPUCU_ANAHTARI) === '1'; } catch (x) { return false; } }
    function ekranIpucu(aciklamalar, uyarilar) {
        const acik = ipucuAcikMi();
        const metin = e('div', { sinif: 'i-ipucu-metin', hidden: !acik }, aciklamalar.filter(Boolean).map(function(x) { return typeof x === 'string' ? e('span', { metin: x }) : x; }));
        const b = e('button', { sinif: 'i-ipucu-ac', type: 'button', 'aria-expanded': acik ? 'true' : 'false', title: 'Bu ekranın ne gösterdiğini ve neyin listede olmadığını açıklar' },
            [e('span', { sinif: 'soru', metin: '?' }), acik ? 'Açıklamayı gizle' : 'Bu ekran hakkında']);
        b.addEventListener('click', function() {
            const ac = metin.hidden;
            metin.hidden = !ac;
            b.setAttribute('aria-expanded', ac ? 'true' : 'false');
            b.lastChild.textContent = ac ? 'Açıklamayı gizle' : 'Bu ekran hakkında';
            try { if (ac) localStorage.setItem(IPUCU_ANAHTARI, '1'); else localStorage.removeItem(IPUCU_ANAHTARI); } catch (x) {}
        });
        const u = (uyarilar || []).filter(Boolean);
        return e('div', { sinif: 'i-dl-ipucu i-ipucu m-ek' }, [b].concat(u.map(function(x) { return typeof x === 'string' ? e('span', { sinif: 'uyari', metin: x }) : x; }), [metin]));
    }
    // ── Satır seçimi (1.12.2026; kullanıcı: "bütün sekmelerde checkbox ile seçim olsun") ──
    // Dosya Listesi, Tebligatlar, Haciz: dosya seçimi (`d.secim`, sekmeler arasında ortak). Kesinleştirme (`d.ks.secim`)
    // ve Sorgu (`d.sg.secim`): borçlu seçimi. Seçim varsa toplu işler ve liste düğmeleri yalnız seçililere, yoksa
    // süzgeçtekilere işler.
    function borcluSecimi() { return d.sekme === 'kesin' ? d.ks.secim : d.sekme === 'sorgu' ? d.sg.secim : null; }
    function secimSayisi() { const b = borcluSecimi(); return b ? b.size : d.secim.size; }
    // "seçili" / "süzgeçteki" (plan kutularındaki kapsam sözü; büyük harfle başlayabilir).
    function kapsamSoz(buyuk) { const w = secimSayisi() ? 'seçili' : 'süzgeçteki'; return buyuk ? w.charAt(0).toLocaleUpperCase('tr-TR') + w.slice(1) : w; }
    // Satır başındaki seçim hücresi (satıra tıklama dosya kartını açar; kutu açmaz).
    function secimHucresi(secili, ad, degistir, sinif, veri) {
        const oz = { type: 'checkbox', sinif: sinif, checked: secili, 'aria-label': ad };
        Object.keys(veri || {}).forEach(function(k) { oz[k] = veri[k]; });
        const k = e('input', oz);
        k.addEventListener('click', function(ev) { ev.stopPropagation(); });
        k.addEventListener('change', function() { degistir(k.checked); });
        return e('td', { sinif: 'sec', onclick: function(ev) { ev.stopPropagation(); } }, [k]);
    }
    // Sayfadaki bütün satırları seçen başlık kutusu.
    function sayfaSecimBasligi(sinif, ad) {
        const k = e('input', { type: 'checkbox', 'aria-label': ad, title: 'Bu sayfadaki satırları seç / bırak' });
        k.addEventListener('change', function() {
            const tablo = k.closest('table');
            if (!tablo) return;
            tablo.querySelectorAll('input.' + sinif).forEach(function(x) { if (x.checked !== k.checked) { x.checked = k.checked; x.dispatchEvent(new Event('change')); } });
        });
        return e('th', { sinif: 'sec' }, [k]);
    }
    // Seçim çubuğu: "Süzgeçteki N … seç" (bütün sayfalar), "Seçimi kaldır", sayaç, kapsam notu.
    function satirSecimCubugu(toplam, birim, kimlikGetir, bosalt) {
        const n = secimSayisi();
        const tumu = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Süzgeçteki ' + sayi(toplam) + ' ' + birim + ' seç', disabled: !toplam,
            title: 'Süzgeçteki bütün satırları seçer (bütün sayfalar); önceki seçime eklenir',
            onclick: async function() {
                tumu.disabled = true;
                try { await kimlikGetir(); } catch (x) { bildir(x.message, 'hata'); }
                tumu.disabled = false;
            } });
        return e('div', { sinif: 'i-secim', stil: 'display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:6px 0' }, [
            tumu,
            e('button', { sinif: 'i-d kucuk i-secim-birak', type: 'button', metin: 'Seçimi kaldır', disabled: !n, onclick: bosalt }),
            e('span', { sinif: 'i-secim-sayi alt', metin: n ? sayi(n) + ' ' + birim + ' seçili' : 'Seçili ' + birim + ' yok' }),
            e('span', { sinif: 'alt i-secim-not', metin: n ? '· Toplu işler ve liste düğmeleri yalnız seçililere işler.' : '· Seçim yoksa toplu işler ve liste düğmeleri süzgeçtekilere işler.' })
        ]);
    }
    // Kesinleştirme seçimi değişti: sayaç, kutular, liste düğmeleri; açık plan kutusu eski kapsamı gösterdiği için kapanır.
    function ksSecimYaz() {
        const n = d.ks.secim.size;
        if (!kok) return;
        kok.querySelectorAll('input.i-ks-sec').forEach(function(k) { k.checked = d.ks.secim.has(Number(k.getAttribute('data-bag'))); });
        const sayac = kok.querySelector('.i-secim-sayi');
        if (sayac) sayac.textContent = n ? sayi(n) + ' borçlu seçili' : 'Seçili borçlu yok';
        const birak = kok.querySelector('.i-secim-birak');
        if (birak) birak.disabled = !n;
        const elle = kok.querySelector('.i-ks-elle');
        if (elle) elle.disabled = !n;
        const not = kok.querySelector('.i-secim-not');
        if (not) not.textContent = n ? '· Toplu işler ve liste düğmeleri yalnız seçililere işler.' : '· Seçim yoksa toplu işler ve liste düğmeleri süzgeçtekilere işler.';
        listeCubuguYenile();
        if (d.ks.onay) { d.ks.onay = null; aktifCiz(); }
    }

    // Durum kartları (1.12.2026): sayısı 0 olan kart gizlenir (seçili olan kalır); hepsi 0 ise kartlar görünür kalır.
    function sifirKartGizle(kap) {
        const l = Array.prototype.slice.call(kap.querySelectorAll('.i-asama'));
        const sifir = function(b) { const n = b.querySelector('.n'); return n && n.textContent.trim() === '0' && !b.classList.contains('on'); };
        if (l.some(function(b) { return !sifir(b); })) l.forEach(function(b) { if (sifir(b)) b.hidden = true; });
        return kap;
    }


    // ── Tablo düzeni (1.12.2026, kullanıcı isteği: "tabloyu UI ve UX olarak tekrar ele al") ──
    // Sekmelerin listeleri (Süreçler hariç) `tabloKutusu` ile kurulur; tablo sayfaya girince `tabloDuzeni` çalışır:
    //   • sütun genişliği: ilk veriyle doğal genişlik ölçülür, en çok TABLO_EN_GENIS px; tablo sabit düzene geçer ve metin
    //     alt satıra iner (tek satırda sonsuza uzamaz, "…" ile kesilmez);
    //   • kullanıcı başlığın sağ kenarını sürükleyerek genişliği değiştirir (çift tık: varsayılan), başlığı sürükleyerek
    //     sütunu taşır, "Sütunlar ▾" ile gizler / gösterir / sıralar. Ayarlar bu bilgisayarın tarayıcısında, tablo başına;
    //   • seçim sütunu ve ilk iki veri sütunu sağa kayarken yerinde durur (hangi satırda olduğu unutulmaz);
    //   • tablonun üstünde alttakiyle eşzamanlı ikinci yatay kaydırma çubuğu; kutu görünen alan kadar yüksek (alttaki
    //     çubuğa inmek için sayfa sonuna gitmek gerekmez).
    // Telefonda (cu-mobil) tablolar kart görünümündedir; bu düzen uygulanmaz.
    const TABLO_ONEK = 'cu-tablo:';
    const TABLO_EN_GENIS = 260, TABLO_EN_DAR = 48, TABLO_DONDUR = 2;
    const tabloVarsayilan = {};
    function tabloAyari(a) { try { return JSON.parse(localStorage.getItem(TABLO_ONEK + a) || '{}') || {}; } catch (x) { return {}; } }
    function tabloAyariYaz(a, v) {
        try {
            const bos = !v || ((!v.sira || !v.sira.length) && (!v.gen || !Object.keys(v.gen).length) && (!v.gizli || !v.gizli.length));
            if (bos) localStorage.removeItem(TABLO_ONEK + a); else localStorage.setItem(TABLO_ONEK + a, JSON.stringify(v));
        } catch (x) {}
    }
    function mobilKip() { return document.documentElement.classList.contains('cu-mobil'); }
    function tabloKutusu(tablo, anahtar) {
        const kutu = e('div', { sinif: 'i-dl-kutu', 'data-tablo': anahtar }, [tablo]);
        // Telefonda kart görünümü: yalnız "Sütunlar ▾" (gizle / göster); genişlik, taşıma ve üst kaydırma yok.
        const ust = mobilKip() ? null : e('div', { sinif: 'i-ust-kaydir', title: 'Tabloyu yana kaydırın' }, [e('div')]);
        const dugme = e('button', { sinif: 'i-d kucuk i-sutun-dugme', type: 'button', metin: 'Sütunlar ▾', 'aria-haspopup': 'dialog',
            title: 'Sütunları gizleyin, gösterin, sıralayın; genişlik için başlığın sağ kenarını, taşımak için başlığı sürükleyin' });
        dugme.addEventListener('click', function() { sutunMenusu(kutu, dugme); });
        return e('div', { sinif: 'i-tablo' }, [e('div', { sinif: 'i-tablo-cubuk' }, [dugme, ust]), kutu]);
    }
    function tablolariDuzenle() {
        if (!kok) return;
        kok.querySelectorAll('.i-dl-kutu[data-tablo]:not([data-duzen])').forEach(tabloDuzeni);
    }
    // Telefonda: hücrelere başlık adı (kartta "Ad: değer"; etiketi olmayan tablolar için) ve gizli sütunlar.
    function mobilTabloDuzeni(kutu, tablo, anahtarlar) {
        const n = anahtarlar.length;
        tabloSatirlari(tablo, n).forEach(function(tr) {
            Array.prototype.forEach.call(tr.cells, function(td, i) {
                const k = anahtarlar[i];
                if (!td.hasAttribute('data-ad') && k && k.indexOf('__') !== 0) td.setAttribute('data-ad', k.replace(/#\d+$/, ''));
            });
        });
        const gizli = tabloAyari(kutu.getAttribute('data-tablo')).gizli || [];
        tablo.querySelectorAll('[data-tk]').forEach(function(x) { x.classList.toggle('i-gizli', gizli.indexOf(x.getAttribute('data-tk')) >= 0); });
    }
    function tabloSatirlari(tablo, n) {
        return Array.prototype.filter.call(tablo.querySelectorAll(':scope > tbody > tr'), function(tr) { return tr.cells.length === n; });
    }
    function tabloDuzeni(kutu) {
        kutu.setAttribute('data-duzen', '1');
        const tablo = kutu.querySelector(':scope > table');
        if (!tablo || !tablo.tHead || !tablo.tHead.rows[0]) return;
        const anahtar = kutu.getAttribute('data-tablo');
        const bas = tablo.tHead.rows[0], n = bas.cells.length;
        const sayac = {};
        const anahtarlar = Array.prototype.map.call(bas.cells, function(th, i) {
            let k = th.classList.contains('sec') || (i === 0 && !th.textContent.trim()) ? '__sec' : th.textContent.replace(/[▲▼↑↓●•]/g, '').replace(/\s+/g, ' ').trim();
            if (!k) k = '__' + i;
            if (sayac[k]) { sayac[k] += 1; k += '#' + sayac[k]; } else sayac[k] = 1;
            th.setAttribute('data-tk', k);
            return k;
        });
        const satirlar = tabloSatirlari(tablo, n);
        satirlar.forEach(function(tr) { Array.prototype.forEach.call(tr.cells, function(td, i) { td.setAttribute('data-tk', anahtarlar[i]); }); });
        if (mobilKip()) { mobilTabloDuzeni(kutu, tablo, anahtarlar); return; }
        const vars = tabloVarsayilan[anahtar] || (tabloVarsayilan[anahtar] = {});
        if (satirlar.length) {
            anahtarlar.forEach(function(k, i) {
                if (vars[k] != null) return;
                const w = Math.ceil(bas.cells[i].getBoundingClientRect().width);
                vars[k] = k === '__sec' ? Math.max(34, Math.min(48, w)) : Math.max(TABLO_EN_DAR, Math.min(TABLO_EN_GENIS, w));
            });
        }
        anahtarlar.forEach(function(k, i) { if (k !== '__sec') sutunTutamagi(kutu, bas.cells[i]); });
        const sol = kutu.scrollLeft, ust = kutu.scrollTop;
        tabloUygula(kutu);
        kutu.scrollLeft = sol; kutu.scrollTop = ust;
        kaydirmaBagla(kutu);
    }
    function tabloSirasi(kutu) {
        const tablo = kutu.querySelector(':scope > table');
        return Array.prototype.map.call(tablo.tHead.rows[0].cells, function(th) { return th.getAttribute('data-tk'); });
    }
    function tabloUygula(kutu) {
        const tablo = kutu.querySelector(':scope > table');
        if (!tablo || !tablo.tHead) return;
        if (mobilKip()) { mobilTabloDuzeni(kutu, tablo, tabloSirasi(kutu)); return; }
        const anahtar = kutu.getAttribute('data-tablo');
        const ayar = tabloAyari(anahtar), vars = tabloVarsayilan[anahtar] || {};
        const bas = tablo.tHead.rows[0], mevcut = tabloSirasi(kutu), n = mevcut.length;
        const sira = (ayar.sira || []).filter(function(k) { return k !== '__sec' && mevcut.indexOf(k) >= 0; });
        mevcut.forEach(function(k) { if (k !== '__sec' && sira.indexOf(k) < 0) sira.push(k); });
        const tam = (mevcut.indexOf('__sec') >= 0 ? ['__sec'] : []).concat(sira);
        [bas].concat(tabloSatirlari(tablo, n)).forEach(function(tr) {
            const harita = {};
            Array.prototype.forEach.call(tr.cells, function(td) { harita[td.getAttribute('data-tk')] = td; });
            tam.forEach(function(k) { if (harita[k]) tr.appendChild(harita[k]); });
        });
        const gizli = ayar.gizli || [];
        tablo.querySelectorAll('[data-tk]').forEach(function(x) { x.classList.toggle('i-gizli', gizli.indexOf(x.getAttribute('data-tk')) >= 0); });
        const gorunur = tam.filter(function(k) { return gizli.indexOf(k) < 0; });
        const eski = tablo.querySelector(':scope > colgroup');
        if (eski) eski.remove();
        tablo.querySelectorAll('.i-dondur').forEach(function(x) { x.classList.remove('i-dondur', 'i-dondur-son'); x.style.left = ''; });
        if (!Object.keys(vars).length) { tablo.classList.remove('i-sar'); tablo.style.width = ''; return; }
        const gen = function(k) { return (ayar.gen && ayar.gen[k]) || vars[k] || 140; };
        const col = e('colgroup', {}, gorunur.map(function(k) { return e('col', { 'data-tk': k, stil: 'width:' + gen(k) + 'px' }); }));
        tablo.insertBefore(col, tablo.firstChild);
        tablo.classList.add('i-sar');
        tablo.style.width = gorunur.reduce(function(t, k) { return t + gen(k); }, 0) + 'px';
        // Dondurulan sütunlar: seçim + ilk iki görünen veri sütunu (dar pencerede dondurma yok: tablo kaymaz olur).
        if (kutu.clientWidth > 700) {
            let solX = 0, sayi2 = 0;
            const donan = [];
            for (let i = 0; i < gorunur.length; i++) {
                const k = gorunur[i];
                if (k !== '__sec' && sayi2 >= TABLO_DONDUR) break;
                donan.push([k, solX]);
                solX += gen(k);
                if (k !== '__sec') sayi2 += 1;
            }
            donan.forEach(function(x, j) {
                tablo.querySelectorAll('[data-tk="' + x[0].replace(/"/g, '\\"') + '"]').forEach(function(h) {
                    if (h.tagName === 'COL') return;
                    h.classList.add('i-dondur');
                    if (j === donan.length - 1) h.classList.add('i-dondur-son');
                    h.style.left = x[1] + 'px';
                });
            });
        }
        kutuYuksekligi(kutu);
        ustKaydirmaYenile(kutu);
    }
    function kutuYuksekligi(kutu) {
        const ana = kutu.closest('.i-ana');
        if (!ana) return;
        const cubuk = kutu.parentNode && kutu.parentNode.querySelector('.i-tablo-cubuk');
        kutu.style.maxHeight = Math.max(260, ana.clientHeight - 36 - (cubuk ? cubuk.offsetHeight : 0)) + 'px';
    }
    function ustKaydirmaYenile(kutu) {
        const ust = kutu.parentNode && kutu.parentNode.querySelector('.i-ust-kaydir');
        if (!ust) return;
        ust.firstChild.style.width = kutu.scrollWidth + 'px';
        ust.style.visibility = kutu.scrollWidth > kutu.clientWidth + 1 ? 'visible' : 'hidden';
        ust.scrollLeft = kutu.scrollLeft;
    }
    function kaydirmaBagla(kutu) {
        const ust = kutu.parentNode && kutu.parentNode.querySelector('.i-ust-kaydir');
        if (!ust || ust.getAttribute('data-bagli')) return;
        ust.setAttribute('data-bagli', '1');
        let kilit = false;
        ust.addEventListener('scroll', function() { if (kilit) return; kilit = true; kutu.scrollLeft = ust.scrollLeft; kilit = false; });
        kutu.addEventListener('scroll', function() { if (kilit) return; kilit = true; ust.scrollLeft = kutu.scrollLeft; kilit = false; });
    }
    // Başlığın sağ kenarı: genişlik (sürükle; çift tık varsayılan). Başlık: sürükleyerek taşı.
    function sutunTutamagi(kutu, th) {
        if (th.querySelector(':scope > .i-sutun-tut')) return;
        const k = th.getAttribute('data-tk'), anahtar = kutu.getAttribute('data-tablo');
        const tablo = kutu.querySelector(':scope > table');
        const tut = e('span', { sinif: 'i-sutun-tut', title: 'Sürükleyerek daraltın / genişletin; çift tıklayınca varsayılan genişlik' });
        tut.addEventListener('click', function(ev) { ev.stopPropagation(); ev.preventDefault(); });
        let sonBasis = 0;
        const varsayilanaDon = function() {
            const a = tabloAyari(anahtar);
            if (a.gen) delete a.gen[k];
            tabloAyariYaz(anahtar, a);
            tabloUygula(kutu);
        };
        tut.addEventListener('pointerdown', function(ev) {
            const col = tablo.querySelector(':scope > colgroup > col[data-tk="' + k.replace(/"/g, '\\"') + '"]');
            if (!col) return;
            ev.preventDefault(); ev.stopPropagation();
            // Çift tık (pointerdown varsayılanı engellendiği için dblclick gelmez): 400 ms içinde ikinci basış.
            if (ev.timeStamp - sonBasis < 400) { sonBasis = 0; varsayilanaDon(); return; }
            sonBasis = ev.timeStamp;
            const x0 = ev.clientX, w0 = parseFloat(col.style.width) || col.getBoundingClientRect().width, t0 = parseFloat(tablo.style.width) || tablo.offsetWidth;
            let w = w0;
            try { tut.setPointerCapture(ev.pointerId); } catch (y) {}
            th.classList.add('i-boyut');
            const hareket = function(e2) {
                w = Math.max(TABLO_EN_DAR, Math.round(w0 + e2.clientX - x0));
                col.style.width = w + 'px';
                tablo.style.width = (t0 + w - w0) + 'px';
            };
            const bitir = function() {
                tut.removeEventListener('pointermove', hareket);
                tut.removeEventListener('pointerup', bitir);
                tut.removeEventListener('pointercancel', bitir);
                th.classList.remove('i-boyut');
                const a = tabloAyari(anahtar);
                a.gen = a.gen || {};
                a.gen[k] = w;
                tabloAyariYaz(anahtar, a);
                tabloUygula(kutu);
            };
            tut.addEventListener('pointermove', hareket);
            tut.addEventListener('pointerup', bitir);
            tut.addEventListener('pointercancel', bitir);
        });
        tut.addEventListener('dblclick', function(ev) { ev.stopPropagation(); ev.preventDefault(); });
        th.appendChild(tut);
        // Taşıma: başlık sürüklenir (kutu / seçim / tutamak üzerinden başlayan sürükleme taşıma değildir).
        th.addEventListener('pointerdown', function(ev) { th.draggable = !ev.target.closest('input,select,textarea,.i-sutun-tut'); });
        th.addEventListener('dragstart', function(ev) {
            if (!th.draggable) { ev.preventDefault(); return; }
            ev.dataTransfer.effectAllowed = 'move';
            ev.dataTransfer.setData('text/x-cu-sutun', k);
            th.classList.add('i-tasinan');
        });
        th.addEventListener('dragend', function() {
            th.classList.remove('i-tasinan');
            tablo.querySelectorAll('.i-tasima-hedef').forEach(function(x) { x.classList.remove('i-tasima-hedef', 'sag'); });
        });
        th.addEventListener('dragover', function(ev) {
            if (Array.prototype.indexOf.call(ev.dataTransfer.types, 'text/x-cu-sutun') < 0) return;
            ev.preventDefault();
            const r = th.getBoundingClientRect();
            th.classList.add('i-tasima-hedef');
            th.classList.toggle('sag', ev.clientX > r.left + r.width / 2);
        });
        th.addEventListener('dragleave', function() { th.classList.remove('i-tasima-hedef', 'sag'); });
        th.addEventListener('drop', function(ev) {
            const kaynak = ev.dataTransfer.getData('text/x-cu-sutun');
            const sag = th.classList.contains('sag');
            th.classList.remove('i-tasima-hedef', 'sag');
            if (!kaynak || kaynak === k) return;
            ev.preventDefault();
            const sira = tabloSirasi(kutu).filter(function(x) { return x !== '__sec' && x !== kaynak; });
            const yer = sira.indexOf(k);
            if (yer < 0) return;
            sira.splice(sag ? yer + 1 : yer, 0, kaynak);
            const a = tabloAyari(anahtar);
            a.sira = sira;
            tabloAyariYaz(anahtar, a);
            tabloUygula(kutu);
        });
    }
    // "Sütunlar ▾": göster / gizle, ↑ ↓ ile sırala (sürüklemeden de), varsayılana dön.
    let sutunPenceresi = null;
    function sutunMenusuKapat() {
        if (!sutunPenceresi) return;
        sutunPenceresi.remove();
        sutunPenceresi = null;
        document.removeEventListener('mousedown', sutunDisTik, true);
    }
    function sutunDisTik(ev) { if (sutunPenceresi && !sutunPenceresi.contains(ev.target) && !ev.target.closest('.i-sutun-dugme')) sutunMenusuKapat(); }
    function sutunMenusu(kutu, dugme) {
        if (sutunPenceresi) { sutunMenusuKapat(); return; }
        const anahtar = kutu.getAttribute('data-tablo');
        const pen = e('div', { sinif: 'i-sutun-menu', role: 'dialog', 'aria-label': 'Sütunlar' });
        const ciz2 = function() {
            bos(pen);
            const a = tabloAyari(anahtar), gizli = a.gizli || [];
            const sira = tabloSirasi(kutu).filter(function(k) { return k !== '__sec'; });
            pen.appendChild(e('div', { sinif: 'i-sutun-menu-bas' }, [e('b', { metin: 'Sütunlar' }), e('span', { sinif: 'alt', metin: 'İşaretli olanlar görünür' })]));
            sira.forEach(function(k, i) {
                const kutucuk = e('input', { type: 'checkbox', checked: gizli.indexOf(k) < 0, 'aria-label': k + ' sütununu göster' });
                kutucuk.addEventListener('change', function() {
                    const b = tabloAyari(anahtar);
                    b.gizli = (b.gizli || []).filter(function(x) { return x !== k; });
                    if (!kutucuk.checked) b.gizli.push(k);
                    tabloAyariYaz(anahtar, b);
                    tabloUygula(kutu);
                });
                const tasi = function(yon) {
                    return function() {
                        const s2 = tabloSirasi(kutu).filter(function(x) { return x !== '__sec'; });
                        const j = s2.indexOf(k), h = j + yon;
                        if (j < 0 || h < 0 || h >= s2.length) return;
                        s2.splice(j, 1); s2.splice(h, 0, k);
                        const b = tabloAyari(anahtar);
                        b.sira = s2;
                        tabloAyariYaz(anahtar, b);
                        tabloUygula(kutu);
                        ciz2();
                        const odak = pen.querySelector('[data-sutun="' + k.replace(/"/g, '\\"') + '"] .' + (yon < 0 ? 'yukari' : 'asagi'));
                        if (odak && !odak.disabled) odak.focus();
                    };
                };
                pen.appendChild(e('div', { sinif: 'i-sutun-satir', 'data-sutun': k }, [
                    e('label', {}, [kutucuk, e('span', { metin: k })]),
                    e('button', { sinif: 'i-d kucuk yukari', type: 'button', metin: '↑', title: 'Sola taşı', 'aria-label': k + ' sütununu sola taşı', disabled: i === 0, onclick: tasi(-1) }),
                    e('button', { sinif: 'i-d kucuk asagi', type: 'button', metin: '↓', title: 'Sağa taşı', 'aria-label': k + ' sütununu sağa taşı', disabled: i === sira.length - 1, onclick: tasi(1) })]));
            });
            pen.appendChild(e('div', { sinif: 'i-sutun-menu-alt' }, [
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Varsayılana dön', title: 'Genişlik, sıra ve gizli sütunlar sıfırlanır',
                    onclick: function() { tabloAyariYaz(anahtar, null); delete tabloVarsayilan[anahtar]; sutunMenusuKapat(); aktifCiz(); } }),
                e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Kapat', onclick: sutunMenusuKapat })]));
        };
        ciz2();
        const r = dugme.getBoundingClientRect(), kr = kok.getBoundingClientRect();
        pen.style.top = Math.round(r.bottom - kr.top + 4) + 'px';
        pen.style.left = Math.round(Math.max(8, Math.min(r.left - kr.left, kr.width - 320))) + 'px';
        kok.appendChild(pen);
        sutunPenceresi = pen;
        document.addEventListener('mousedown', sutunDisTik, true);
        const ilk = pen.querySelector('input');
        if (ilk) ilk.focus();
    }
    window.addEventListener('resize', function() {
        if (!kok) return;
        kok.querySelectorAll('.i-dl-kutu[data-duzen]').forEach(function(k) { kutuYuksekligi(k); ustKaydirmaYenile(k); });
    });

    function ciz() {
        if (!kok) return;
        digerMenuKapat();
        sutunMenusuKapat();
        bos(kok);
        const durum = e('div', { sinif: 'i-durum', id: 'cu-icra-durum' });
        kok.appendChild(e('div', { sinif: 'i-bas' }, [
            e('h1', { metin: 'İcra Takip Süreçleri' }), durum, e('div', { sinif: 'i-bosluk' }),
            e('button', { sinif: 'i-d', metin: '–', title: 'Görev çubuğuna küçült (kaldığınız yer korunur)', 'aria-label': 'Küçült',
                          stil: 'min-width:38px;font-weight:700', onclick: kucult }),
            e('button', { sinif: 'i-d', title: 'Sayfayı kapat (görev çubuğundan da çıkar)', 'aria-label': 'Kapat', onclick: kapat },
              [e('span', { sinif: 'm-gizle', metin: 'Kapat' }), e('span', { sinif: 'm-goster', metin: '✕' })])
        ]));
        // Sekmeler takibin sırasıyla ve numaralı (1.12.2026, kolay öğrenme düzeni): Tebligat → Kesinleşme → Sorgu → Haciz.
        // Her gün kullanılmayanlar "Diğer ▾" menüsünde; seçiliyse düğmede adı yazar.
        const digerOn = DIGER_SEKMELER.find(function(s) { return s[0] === d.sekme; });
        const digerDugme = e('button', { sinif: 'i-diger' + (digerOn ? ' on' : ''), type: 'button', role: 'tab', 'aria-haspopup': 'menu', 'aria-expanded': 'false',
            title: 'Süreçler, Dosya Bağları, Kesinleşme Süreleri, Resmî Tatiller', onclick: function() { digerMenuAc(digerDugme); } },
            [digerOn ? 'Diğer: ' + digerOn[1] : 'Diğer', e('span', { sinif: 'ok', metin: ' ▾' })]);
        kok.appendChild(e('div', { sinif: 'i-sekmeler', role: 'tablist' }, ANA_SEKMELER.map(function(s) {
            return e('button', { sinif: anaSekmeOn(s[0]) ? 'on' : '', role: 'tab', title: s[3], onclick: function() { sekmeAc(s[0]); } },
                s[2] ? [e('span', { sinif: 'no', metin: s[2] }), s[1]] : [s[1]]);
        }).concat([digerDugme])));
        if (dosyaSekmesi()) {
            kok.appendChild(e('div', { id: 'cu-icra-liste' }, [listeCubugu()]));
            if (d.listeler === null) listeleriYukle().then(listeCubuguYenile);
        }
        govde = e('div', { sinif: 'i-govde' });
        kok.appendChild(govde);
        kok.classList.remove('kaydi');
        const onSekme = kok.querySelector('.i-sekmeler button.on');
        if (onSekme && dar()) { const sk = onSekme.parentNode; sk.scrollLeft = Math.max(0, onSekme.offsetLeft - 40); }
        durumYaz();
    }
    // Telefonda liste kayınca başlık ve dosya listesi bandı gizlenir, en üste dönünce geri gelir. Kısa listede gizleme
    // yapılmaz (gizleyince kaydırma payı biter, bant geri gelir: titreme).
    function mobilKaydirma(ev) {
        const a = ev.target;
        if (!kok || !a || !a.classList || !a.classList.contains('i-ana') || !document.documentElement.classList.contains('cu-mobil')) return;
        if (a.scrollTop > 80 && a.scrollHeight - a.clientHeight > 260) kok.classList.add('kaydi');
        else if (a.scrollTop < 8) kok.classList.remove('kaydi');
    }
    // Telefonda araçlar ve süzgeçler (m-ek) "Araçlar" düğmesinin arkasında; durum sekmeler arasında korunur.
    function mEk(x) { if (x && x.classList) x.classList.add('m-ek'); return x; }
    function mAracDugmesi(ana) {
        if (d.mArac) ana.classList.add('m-acik');
        const b = e('button', { sinif: 'i-d kucuk m-ac', type: 'button', 'aria-expanded': d.mArac ? 'true' : 'false', metin: d.mArac ? 'Araçları gizle' : 'Araçlar ▾',
            title: 'Güncelleme düğmeleri ve süzgeçler' });
        b.addEventListener('click', function() {
            d.mArac = !d.mArac;
            ana.classList.toggle('m-acik', d.mArac);
            b.textContent = d.mArac ? 'Araçları gizle' : 'Araçlar ▾';
            b.setAttribute('aria-expanded', d.mArac ? 'true' : 'false');
        });
        return b;
    }
    // Kart görünümü için hücrelere sütun kimliği ve adı; boş ("—") hücreler telefonda gizlenir.
    function hucreEtiketle(tr, sutunlar) {
        Array.prototype.forEach.call(tr.children, function(td, i) {
            const c = sutunlar[i];
            if (!c) return;
            td.setAttribute('data-s', c.k || c.s);
            td.setAttribute('data-ad', c.ad);
            if (td.textContent.trim() === '—') td.classList.add('bos');
        });
        return tr;
    }

    // ── Dosya listeleri (23.11.2026, kullanıcı isteği; sunucu: src/icra_listeler.rs) ──
    // Adlı, SABİT dosya grupları (büro ortak). Seçili liste bütün dosya sekmelerinde ortaktır: her sekme yalnız o listedeki
    // dosyaları gösterir, sekmenin kendi süzgeçleri listenin içinde çalışır; toplu tarama da (kapsamı süzgeçten gelir)
    // liste dışına istek atmaz. Dosya Listesi'nde süzgeçtekiler, Süreçler / Tebligatlar'da seçililer listeye eklenir.
    const LISTE_ANAHTARI = 'cu-icra-dosya-listesi';
    function dosyaSekmesi() { return ['dosyalar', 'kesin', 'surec', 'tebligat', 'sorgu', 'haciz'].indexOf(d.sekme) >= 0; }
    async function listeleriYukle() {
        try { d.listeler = await istek('listeler'); } catch (x) { d.listeler = []; bildir(x.message, 'hata'); }
        // Silinmiş liste seçili kalmasın.
        if (d.secListe && !d.listeler.some(function(l) { return l.id === d.secListe; })) listeSecimiYaz(null);
    }
    function listeSecimiYaz(id) {
        d.secListe = id || null;
        try { if (id) localStorage.setItem(LISTE_ANAHTARI, String(id)); else localStorage.removeItem(LISTE_ANAHTARI); } catch (x) {}
    }
    function seciliListe() { return (d.listeler || []).find(function(l) { return l.id === d.secListe; }) || null; }
    function listeSec(id) {
        listeSecimiYaz(id);
        // Liste dışındaki dosyalar seçili kalırsa toplu işlem onlara giderdi: seçim temizlenir (Sorgu'daki borçlu seçimi de:
        // sunucu onu süzgeçle kesiştirir, görünmeyen seçililer sessizce düşer ve plan başlığı yanlış sayı gösterirdi).
        d.secim.clear();
        if (d.sg) d.sg.secim.clear();
        [d.filtre, d.dl && d.dl.filtre, d.ks && d.ks.filtre, d.sg && d.sg.filtre, d.teb && d.teb.filtre].forEach(function(f) { if (f) f.sayfa = 1; });
        // Sorgu alt sekmeleri (tür listeleri) kendi durumlarını tutar: küçük listede boş sayfada kalınmasın.
        Object.keys(d.sgt || {}).forEach(function(k) { if (d.sgt[k].filtre) d.sgt[k].filtre.sayfa = 1; });
        Object.keys((d.hz && d.hz.durumlar) || {}).forEach(function(k) { d.hz.durumlar[k].filtre.sayfa = 1; });
        ciz();
        yukle();
    }
    function listeCubuguYenile() {
        const t = kok && kok.querySelector('#cu-icra-liste');
        if (t) t.replaceChildren(listeCubugu());
    }
    function listeCubugu() {
        const ls = d.listeler || [];
        const secili = seciliListe();
        const kutu = e('div', { sinif: 'i-liste-cubuk' + (secili ? ' secili' : ''), role: 'group', 'aria-label': 'Listelerim' });
        const sec = e('select', { 'aria-label': 'Görüntülenecek kayıtlı liste', title: 'Listelerim: sizin oluşturduğunuz adlı dosya grubu. Seçilirse bütün sekmeler yalnız o listedeki dosyaları gösterir.' },
            [e('option', { value: '', metin: 'Seçilmedi (bütün dosyalar)' })].concat(ls.map(function(l) {
            return e('option', { value: String(l.id), selected: !!secili && l.id === secili.id, metin: l.ad + ' (' + l.dosya_sayisi + ' dosya)' });
        })));
        sec.addEventListener('change', function() { listeSec(parseInt(sec.value, 10) || null); });
        if (d.listeAcik) kutu.classList.add('acik');
        kutu.appendChild(e('b', { metin: 'Listelerim' }));
        kutu.appendChild(sec);
        const dahasi = e('button', { sinif: 'i-d kucuk i-liste-dahasi', type: 'button', metin: d.listeAcik ? '▴' : '⋯',
            title: 'Liste işlemleri', 'aria-label': 'Liste işlemleri', 'aria-expanded': d.listeAcik ? 'true' : 'false' });
        dahasi.addEventListener('click', function() {
            d.listeAcik = !d.listeAcik;
            kutu.classList.toggle('acik', d.listeAcik);
            dahasi.textContent = d.listeAcik ? '▴' : '⋯';
            dahasi.setAttribute('aria-expanded', d.listeAcik ? 'true' : 'false');
        });
        kutu.appendChild(dahasi);
        if (secili) {
            kutu.appendChild(e('button', { sinif: 'i-d kucuk', type: 'button', metin: '× Liste seçimini kaldır', title: 'Liste silinmez; yeniden bütün dosyalar görünür', onclick: function() { listeSec(null); } }));
            const m = 'Yalnız bu listedeki ' + secili.dosya_sayisi + ' dosya (' + secili.acik_sayisi + ' açık); süzgeçler listenin içinde çalışır.'
                + (secili.aciklama ? ' · ' + secili.aciklama : '');
            kutu.appendChild(e('span', { sinif: 'alt', title: m, metin: m }));
        } else if (d.listeler && !ls.length && d.sekme === 'dosyalar') {
            const m = 'Henüz kayıtlı liste yok: dosyaları süzüp "Süzgeçtekileri listeye ekle…" ile oluşturabilirsiniz.';
            kutu.appendChild(e('span', { sinif: 'alt', title: m, metin: m }));
        }
        kutu.appendChild(e('div', { sinif: 'i-bosluk' }));
        const dugme = function(metin, title, fn) { return e('button', { sinif: 'i-d kucuk', type: 'button', metin: metin, title: title, onclick: fn }); };
        // Listeye ekle / çıkar (1.12.2026): işaretli satır varsa seçililer, yoksa süzgeçtekiler. Kesinleştirme ve Sorgu'da
        // satırlar borçludur: seçili borçluların dosyaları eklenir. Süreçler eski düzenini korur.
        if (LISTE_SEKMELERI.indexOf(d.sekme) >= 0 && !(d.sekme === 'sorgu' && d.sg.alt && !d.sg.secim.size)) {
            const n = secimSayisi(), borclu = !!borcluSecimi();
            const ne = n ? (borclu ? 'seçili ' + sayi(n) + ' borçlunun dosyalarını' : 'seçili ' + sayi(n) + ' dosyayı') : 'süzgeçtekileri';
            const Ne = ne.charAt(0).toLocaleUpperCase('tr-TR') + ne.slice(1);
            const kaynak = n ? 'secim' : 'suzgec';
            kutu.appendChild(dugme(Ne + ' listeye ekle…', n ? 'Satırlarda işaretli olanları yeni ya da mevcut bir listeye ekler' : 'Süzgeçteki bütün dosyaları (bütün sayfalar) yeni ya da mevcut bir listeye ekler',
                function() { listeyeEklePenceresi(kaynak); }));
            kutu.appendChild(dugme(Ne + ' listeden çıkar…', secili ? '"' + secili.ad + '" listesinden çıkarır' : 'Hangi listeden çıkarılacağı sorulur', function() { listedenCikar(kaynak); }));
            kutu.appendChild(dugme(Ne + ' pasife al…', 'Pasif dosyalar Dosya Listesi\'nde "İşlemde" seçiliyken görünmez; toplu işler (sorgu, haciz) bu dosyalara istek atmaz. Geri alınabilir (aktife al).', function() { buroDurumuToplu(kaynak, 'pasif'); }));
            kutu.appendChild(dugme(Ne + ' aktife al…', 'Pasif dosyaları yeniden işleme alır', function() { buroDurumuToplu(kaynak, 'aktif'); }));
        } else if (d.sekme === 'surec') {
            kutu.appendChild(dugme('Seçilileri listeye ekle…', 'Satırlarda işaretli dosyaları bir listeye ekler', function() { listeyeEklePenceresi('secim'); }));
            if (secili) kutu.appendChild(dugme('Seçilileri listeden çıkar…', 'İşaretli dosyaları bu listeden çıkarır', function() { listedenCikar('secim'); }));
        }
        kutu.appendChild(dugme('Listeleri yönet', 'Kayıtlı listelerin adını ya da açıklamasını değiştirin, listeyi silin', listeYonet));
        // Bu sekmenin işleriyle yapılan son güncellemenin değişiklikleri (1.12.2026).
        if (DEGISIM_TURLERI[d.sekme]) kutu.appendChild(dugme('Son değişiklikler', 'Bu sekmeden yapılan son UYAP güncellemesinde değişen dosyalar (UYAP\'a istek atmaz)', function() { degisimAc(null); }));
        return kutu;
    }
    const LISTE_SEKMELERI = ['dosyalar', 'tebligat', 'kesin', 'sorgu', 'haciz'];
    // İşlenecek dosyalar: satırlarda seçililer ya da sekmenin süzgecindekiler (bütün sayfalar). Borçlu satırlı
    // sekmelerde (Kesinleştirme, Sorgu) borçluların dosyaları (`borclu_dosyalari`, tekil).
    async function listeKaynagi(kaynak) {
        if (kaynak === 'secim') {
            const b = borcluSecimi();
            if (b) {
                if (!b.size) throw new Error('Önce satırlardaki kutularla borçlu seçin.');
                const idler = await istek('borclu_dosyalari', { secim: Array.from(b) });
                return { ad: 'seçili ' + b.size + ' borçlunun ' + idler.length + ' dosyası', idler: idler };
            }
            if (!d.secim.size) throw new Error('Önce satırlardaki kutularla dosya seçin.');
            return { ad: 'seçili ' + d.secim.size + ' dosya', idler: Array.from(d.secim) };
        }
        let idler;
        if (d.sekme === 'tebligat') idler = await istek('tebligat_dosya_kimlikleri?' + tebSorgusu(true));
        else if (d.sekme === 'haciz') idler = await istek('haciz_dosya_kimlikleri?' + hzSorgusu(true));
        else if (d.sekme === 'kesin') idler = (await istek('kesinlestirme_kimlikleri?' + dlSorgusu(true) + '&is=hepsi')).dosyalar;
        else if (d.sekme === 'sorgu') {
            if (d.sg.alt) throw new Error('Tür sekmesinde süzgeçtekiler listeye eklenmez: "Tümü" sekmesine geçin ya da satır seçin.');
            idler = await istek('sorgu_dosya_kimlikleri?' + dlSorgusu(true));
        } else idler = await istek('dosyalar_kimlikleri?' + dlSorgusu(true) + '&mod=');
        if (!idler.length) throw new Error('Süzgeçte dosya yok.');
        return { ad: 'süzgeçteki ' + idler.length + ' dosya', idler: idler };
    }
    function kucukPencere(baslik, cocuklar, genislik) {
        const ortu = e('div', { sinif: 'i-ortu', role: 'dialog', 'aria-modal': 'true', 'aria-label': baslik });
        const kapat = function() { ortu.remove(); };
        ortu.addEventListener('mousedown', function(ev) { if (ev.target === ortu) kapat(); });
        ortu.addEventListener('keydown', function(ev) { if (ev.key === 'Escape') kapat(); });
        ortu.appendChild(e('div', { sinif: 'i-pencere', stil: 'width:min(' + (genislik || 520) + 'px,calc(100vw - 24px))' },
            [e('div', { stil: 'font-weight:700;font-size:15px;margin-bottom:8px', metin: baslik })].concat(cocuklar)));
        kok.appendChild(ortu);
        return kapat;
    }
    async function listeDegisti(mesaj) {
        bildir(mesaj);
        await listeleriYukle();
        listeCubuguYenile();
        if (d.secListe) yukle();
    }
    async function listeyeEklePenceresi(kaynak) {
        let k;
        try { k = await listeKaynagi(kaynak); } catch (x) { bildir(x.message, 'hata'); return; }
        if (d.listeler === null) await listeleriYukle();
        const ls = d.listeler || [];
        const mevcut = e('select', { 'aria-label': 'Eklenecek liste' }, ls.map(function(l) {
            return e('option', { value: String(l.id), selected: l.id === d.secListe, metin: l.ad + ' (' + l.dosya_sayisi + ' dosya)' });
        }));
        const yeniAd = e('input', { type: 'text', placeholder: 'Yeni listenin adı (ör. Bankalar — Kesinleşme bekleyen)', 'aria-label': 'Yeni liste adı', stil: 'width:100%' });
        const aciklama = e('input', { type: 'text', placeholder: 'Açıklama (isteğe bağlı)', 'aria-label': 'Açıklama', stil: 'width:100%;margin-top:6px' });
        const secenek = function(deger, ad, ic) {
            const r = e('input', { type: 'radio', name: 'i-liste-hedef', value: deger, checked: deger === (ls.length ? 'mevcut' : 'yeni') });
            return e('div', { stil: 'margin:8px 0' }, [e('label', { stil: 'display:flex;gap:6px;align-items:center;font-weight:600' }, [r, ad]), e('div', { stil: 'margin:4px 0 0 22px' }, ic)]);
        };
        const ekle = e('button', { sinif: 'i-d ana', type: 'button', metin: 'Ekle' });
        const kapat = kucukPencere('Dosyaları listeye ekle', [
            e('div', { sinif: 'alt', metin: 'Eklenecek: ' + k.ad + '. Liste sabittir; sonradan süzgece uyan dosyalar kendiliğinden girmez.' }),
            ls.length ? secenek('mevcut', 'Mevcut listeye', [mevcut]) : null,
            secenek('yeni', 'Yeni liste', [yeniAd, aciklama]),
            e('div', { stil: 'display:flex;gap:8px;justify-content:flex-end;margin-top:10px' }, [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { kapat(); } }), ekle])
        ]);
        yeniAd.addEventListener('focus', function() { const r = kok.querySelector('input[name="i-liste-hedef"][value="yeni"]'); if (r) r.checked = true; });
        ekle.addEventListener('click', async function() {
            const hedef = (kok.querySelector('input[name="i-liste-hedef"]:checked') || {}).value;
            ekle.disabled = true;
            try {
                let id = parseInt(mevcut.value, 10);
                if (hedef === 'yeni') {
                    if (!yeniAd.value.trim()) { bildir('Yeni listenin adını yazın.'); ekle.disabled = false; yeniAd.focus(); return; }
                    id = (await istek('liste', { ad: yeniAd.value, aciklama: aciklama.value })).id;
                }
                const r = await istek('liste_ekle', { id: id, dosyalar: k.idler });
                kapat();
                await listeDegisti(r.eklenen + ' dosya listeye eklendi' + (k.idler.length > r.eklenen ? ' (' + (k.idler.length - r.eklenen) + ' dosya zaten listedeydi)' : '') + '; listede ' + r.toplam + ' dosya var.');
            } catch (x) { bildir(x.message, 'hata'); ekle.disabled = false; }
        });
    }
    // Toplu büro durumu (05.12.2026): seçili ya da süzgeçteki dosyalar pasife / aktife alınır; geri alınabilir.
    async function buroDurumuToplu(kaynak, durum) {
        let k;
        try { k = await listeKaynagi(kaynak); } catch (x) { bildir(x.message, 'hata'); return; }
        const pasif = durum === 'pasif';
        const notu = e('input', { type: 'text', placeholder: 'Not (isteğe bağlı; ör. aciz vesikası, müvekkil talimatı)', 'aria-label': 'Not', stil: 'width:100%;margin-top:8px' });
        const tamam = e('button', { sinif: 'i-d ana', type: 'button', metin: pasif ? 'Pasife al' : 'Aktife al' });
        const kapat = kucukPencere(pasif ? 'Pasife al' : 'Aktife al', [
            e('div', { metin: k.ad.charAt(0).toLocaleUpperCase('tr-TR') + k.ad.slice(1) + (pasif
                ? ' pasife alınacak. Dosya Listesi\'nde "İşlemde" seçiliyken görünmezler; sorgu ve haciz işleri bu dosyalara istek atmaz. İstediğiniz zaman aktife alabilirsiniz.'
                : ' aktife alınacak (işleme dönecek).') }),
            pasif ? notu : null,
            e('div', { stil: 'display:flex;gap:8px;justify-content:flex-end;margin-top:12px' }, [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { kapat(); } }), tamam])
        ], 480);
        tamam.addEventListener('click', async function() {
            tamam.disabled = true;
            try {
                const r = await istek('islem_durumu_toplu', { dosyalar: k.idler, durum: durum, notu: pasif ? notu.value.trim() : '' });
                kapat();
                bildir(r.degisen + ' dosya ' + (pasif ? 'pasife' : 'aktife') + ' alındı' + (r.dosya_sayisi > r.degisen ? ' (' + (r.dosya_sayisi - r.degisen) + ' dosya zaten ' + (pasif ? 'pasifti' : 'aktifti') + ')' : '') + '.', 'tamam');
                yukle();
            } catch (x) { bildir(x.message, 'hata'); tamam.disabled = false; }
        });
    }
    async function listedenCikar(kaynak) {
        let k;
        try { k = await listeKaynagi(kaynak); } catch (x) { bildir(x.message, 'hata'); return; }
        if (d.listeler === null) await listeleriYukle();
        const ls = d.listeler || [];
        const secili = seciliListe();
        if (!ls.length) { bildir('Kayıtlı liste yok.'); return; }
        // Seçili liste varsa o; yoksa kullanıcı seçer (1.12.2026).
        const listeSec = secili ? null : e('select', { 'aria-label': 'Çıkarılacak liste', stil: 'width:100%;margin-top:8px' },
            ls.map(function(x) { return e('option', { value: String(x.id), metin: x.ad + ' (' + x.dosya_sayisi + ' dosya)' }); }));
        const tamam = e('button', { sinif: 'i-d tehlike', type: 'button', metin: 'Listeden çıkar' });
        const kapat = kucukPencere('Listeden çıkar', [
            e('div', { metin: (secili ? '"' + secili.ad + '" listesinden ' : 'Seçeceğiniz listeden ') + k.ad + ' çıkarılacak. Dosyaların kendisi silinmez.' }),
            listeSec,
            e('div', { stil: 'display:flex;gap:8px;justify-content:flex-end;margin-top:12px' }, [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { kapat(); } }), tamam])
        ], 460);
        tamam.addEventListener('click', async function() {
            tamam.disabled = true;
            const l = secili || ls.find(function(x) { return String(x.id) === listeSec.value; });
            try {
                const r = await istek('liste_cikar', { id: l.id, dosyalar: k.idler });
                kapat();
                await listeDegisti(r.cikan + ' dosya listeden çıkarıldı; listede ' + r.toplam + ' dosya kaldı.');
                if (secili) yukle();
            } catch (x) { bildir(x.message, 'hata'); tamam.disabled = false; }
        });
    }
    async function listeYonet() {
        await listeleriYukle();
        const govdeL = e('div', { sinif: 'i-pencere-ic' });
        const ciz2 = function() {
            bos(govdeL);
            if (!d.listeler.length) { govdeL.appendChild(e('div', { sinif: 'silik', stil: 'padding:12px 0', metin: 'Henüz liste yok. Dosya Listesi sekmesinde süzgeçleyip "Süzgeçtekileri listeye ekle" ile oluşturun.' })); return; }
            d.listeler.forEach(function(l) {
                const ad = e('input', { type: 'text', value: l.ad, 'aria-label': 'Liste adı', stil: 'flex:1 1 180px;min-width:0' });
                const ac = e('input', { type: 'text', value: l.aciklama || '', placeholder: 'Açıklama', 'aria-label': 'Açıklama', stil: 'flex:2 1 220px;min-width:0' });
                const sil = e('button', { sinif: 'i-d kucuk tehlike', type: 'button', metin: 'Sil' });
                sil.addEventListener('click', async function() {
                    if (sil.dataset.onay !== '1') { sil.dataset.onay = '1'; sil.textContent = 'Silinsin mi? (' + l.dosya_sayisi + ' dosya)'; return; }
                    try {
                        await istek('liste_sil', { id: l.id });
                        if (d.secListe === l.id) { listeSecimiYaz(null); d.secim.clear(); }
                        await listeleriYukle(); ciz2(); listeCubuguYenile(); yukle();
                        bildir('"' + l.ad + '" listesi silindi (dosyalar silinmez).');
                    } catch (x) { bildir(x.message, 'hata'); }
                });
                govdeL.appendChild(e('div', { stil: 'display:flex;flex-wrap:wrap;gap:6px;align-items:center;padding:8px 0;border-bottom:1px solid var(--i-kenar)' }, [
                    ad, ac, e('span', { sinif: 'alt', metin: l.dosya_sayisi + ' dosya · ' + l.acik_sayisi + ' açık' }),
                    e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kaydet', onclick: async function() {
                        try { await istek('liste', { id: l.id, ad: ad.value, aciklama: ac.value }); await listeleriYukle(); ciz2(); listeCubuguYenile(); bildir('Kaydedildi.', 'tamam'); }
                        catch (x) { bildir(x.message, 'hata'); }
                    } }),
                    e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Görüntüle', onclick: function() { kapat(); listeSec(l.id); } }),
                    sil]));
            });
        };
        const kapat = kucukPencere('Dosya listeleri', [govdeL, e('div', { stil: 'display:flex;justify-content:flex-end;margin-top:10px' },
            [e('button', { sinif: 'i-d', type: 'button', metin: 'Kapat', onclick: function() { kapat(); } })])], 760);
        ciz2();
    }

    function durumYaz() {
        const el = document.getElementById('cu-icra-durum');
        if (!el) return;
        const o = d.ozet;
        el.textContent = o ? (o.borclu + ' borçlu · ' + o.acik_icra_dosya + ' açık icra dosyası'
            + (o.son_guncelleme ? ' · son güncelleme ' + gunMetni(o.son_guncelleme) + o.son_guncelleme.slice(10) : '')) : '';
    }

    async function yukle() {
        if (!govde) return;
        d.hata = '';
        try {
            if (d.sekme === 'dosyalar') {
                d.dl.liste = await istek('dosyalar?' + dlSorgusu());
                dlCiz();
            } else if (d.sekme === 'kesin') {
                d.ks.liste = await istek('kesinlestirme?' + dlSorgusu());
                ksCiz();
            } else if (d.sekme === 'sorgu') {
                // Alt sekmede o türün kayıt listesi, "Tümü"de borçlu başına liste (ikisi de yalnız veritabanından).
                const alt = d.sg.alt, st = D();
                st.liste = await istek(alt ? 'sorgu_tur_listesi?tur=' + alt + '&' + dlSorgusu() : 'sorgu_listesi?' + dlSorgusu());
                if (alt) sgtSutunlariKur(st, st.liste);
                if (st.liste && st.liste.sekmeler) d.sg.sekmeler = st.liste.sekmeler;
                sgCiz();
            } else if (d.sekme === 'haciz') {
                // Haciz adımlarının listesi (yalnız veritabanından); görünüme özgü sütunlar sunucudan gelir.
                const st = D();
                // Taleplerim: imza listeden ÖNCE alınır; arada gelen talep bir sonraki denetimde yakalanır.
                if (d.hz.gorunum === 'talep') { try { talepImza = (await istek('talep_imza')).imza; } catch (x) { talepImza = null; } }
                st.liste = await istek('haciz_listesi?' + hzSorgusu());
                hzSutunlariKur(st, st.liste);
                if (st.liste && st.liste.gorunumler) d.hz.gorunumler = st.liste.gorunumler;
                hzCiz();
            } else if (d.sekme === 'surec') {
                const sonuc = await Promise.all([istek('ozet'), istek('borclular?' + listeSorgusu())]);
                d.ozet = sonuc[0]; d.liste = sonuc[1];
                durumYaz();
                surecCiz();
            } else if (d.sekme === 'tebligat') {
                d.teb.liste = await istek('tebligatlar?' + tebSorgusu());
                tebCiz();
            } else if (d.sekme === 'bag') {
                d.bag.liste = await istek('baglar?durum=' + encodeURIComponent(d.bag.durum));
                bagCiz();
            } else if (d.sekme === 'sure') {
                sureCiz(await istek('kurallar'));
            } else {
                tatilCiz(await istek('tatiller'));
            }
        } catch (x) {
            d.hata = x.message;
            bos(govde).appendChild(e('div', { sinif: 'i-ana' }, [e('div', { sinif: 'i-hata', metin: d.hata }),
                e('button', { sinif: 'i-d', metin: 'Yeniden dene', onclick: yukle })]));
        }
    }

    function chip(kod, tarih) {
        return e('span', {}, [e('span', { sinif: 'chip', stil: '--r:' + (ASAMA_RENK[kod] || '#8a877e'), metin: ASAMA_KISA[kod] || kod }),
                              tarih ? e('span', { sinif: 'tarih', metin: gunMetni(tarih) }) : null]);
    }

    // ── Süreçler ──
    function surecCiz() {
        bos(govde);
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const o = d.ozet;
        if (o && !o.icra_dosya) {
            ana.appendChild(e('div', { sinif: 'i-bilgi' }, [
                e('div', { stil: 'font-weight:600;color:var(--i-yazi);margin-bottom:4px', metin: 'Büro veritabanında henüz icra dosyası yok.' }),
                'Dosyalar ve tebligatlar UYAP taraması yapıldığında burada görünecek; takip aşaması, kesinleşme ve tebliğ durumu o zaman hesaplanır.',
                e('div', { stil: 'margin-top:10px' }, [gtDugme()])
            ]));
            if (gtGorunsun()) ana.appendChild(gtPaneli());
            return;
        }
        ana.appendChild(e('div', { sinif: 'i-asamalar' }, (o ? o.asamalar : []).map(function(a) {
            return e('button', {
                sinif: 'i-asama' + (d.filtre.asama === a.kod && a.kod ? ' on' : ''), title: a.etiket,
                onclick: function() { d.filtre.asama = d.filtre.asama === a.kod ? '' : a.kod; d.filtre.sayfa = 1; yukle(); }
            }, [e('div', { sinif: 'n', metin: String(a.adet) }), e('div', { sinif: 't', metin: ASAMA_KISA[a.kod] || a.etiket }),
                e('i', { stil: 'background:' + (ASAMA_RENK[a.kod] || '#8a877e') })]);
        })));

        const ara = e('input', { type: 'search', placeholder: 'Dosya no, birim, borçlu ya da alacaklı ara', value: d.filtre.q,
            oninput: function() {
                clearTimeout(araZaman);
                araZaman = setTimeout(function() { d.filtre.q = ara.value; d.filtre.sayfa = 1; yukle(); }, 300);
            } });
        const durumSec = e('select', { 'aria-label': 'Dosya durumu', title: 'UYAP\'taki dosya durumu' },
            DURUMLAR.map(function(x) { const o = e('option', { value: x[0], metin: x[1] }); if (d.filtre.durum === x[0]) o.selected = true; return o; }));
        durumSec.addEventListener('change', function() { d.filtre.durum = durumSec.value; d.filtre.sayfa = 1; yukle(); });
        const tarihKutusu = function(k, ad) {
            const t = e('input', { type: 'date', value: d.filtre[k], title: ad, 'aria-label': ad });
            t.addEventListener('change', function() { if (!tarihTamMi(t.value)) return; d.filtre[k] = t.value; d.filtre.sayfa = 1; yukle(); });
            return t;
        };
        const hesapla = e('button', { sinif: 'i-d i-hesapla', metin: 'Yeniden hesapla' + (d.secim.size ? ' (' + d.secim.size + ' seçili)' : ''),
            title: 'Kesinleşme, tebliğ durumu ve takip aşamasını kayıtlı tebligatlardan yeniden hesaplar (UYAP\'a gitmez). Seçim varsa yalnız seçili dosyalar.',
            onclick: async function() {
                hesapla.disabled = true;
                try {
                    const s = await istek('hesapla', d.secim.size ? { dosyalar: Array.from(d.secim) } : {});
                    bildir(s.guncellenen ? s.guncellenen + ' borçlunun durumu güncellendi.' : 'Değişen durum yok.');
                    yukle();
                } catch (x) { bildir(x.message, 'hata'); hesapla.disabled = false; }
            } });
        ana.appendChild(e('div', { sinif: 'i-arac' }, [ara, mAracDugmesi(ana), mEk(durumSec),
            mEk(e('label', { sinif: 'i-onay', title: 'Açılış tarihi aralığı (iki gün dahil)' },
              ['Açılış', tarihKutusu('acilis_bas', 'Açılış tarihi: başlangıç'), '–', tarihKutusu('acilis_son', 'Açılış tarihi: bitiş')])),
            e('div', { sinif: 'i-bosluk' }), mEk(gtDugme()), mEk(hesapla)]));
        if (gtGorunsun()) ana.appendChild(gtPaneli());
        if (d.filtre.q && document.activeElement !== ara) setTimeout(function() {
            ara.focus(); ara.setSelectionRange(ara.value.length, ara.value.length);
        }, 0);

        seciliCiz(ana);
        ana.appendChild(e('div', { sinif: 'i-suzgecler m-ek' + (dar() ? '' : ' ust') }, (dar() ? TUM_SUZGEC : UST_SUZGEC).map(function(z) { return suzgecKutusu(z, true); })));

        const l = d.liste;
        const suzBaslik = function(z) { return e('th', { sinif: 'suz suz-' + z.k }, [z.baslik || z.ad, dar() ? null : suzgecKutusu(z, false)]); };
        const basliklar = SUZGEC.slice(0, 5).map(suzBaslik).concat([e('th', { metin: 'Takip aşaması' })]).concat(SUZGEC.slice(5).map(suzBaslik));
        const tablo = e('table', { sinif: 'liste' }, [e('thead', {}, [e('tr', {}, basliklar)])]);
        ana.appendChild(secimCubugu(l));
        if (!l || !l.satirlar.length) {
            tablo.appendChild(e('tbody', {}, [e('tr', {}, [e('td', { colspan: '9', sinif: 'silik', stil: 'text-align:center;padding:22px',
                metin: 'Bu ölçütlere uyan dosya yok.' })])]));
            ana.appendChild(e('div', { sinif: 'i-dl-kutu' }, [tablo]));
        } else {
            l.satirlar.forEach(function(s) { tablo.appendChild(borcluGovdesi(s)); });
            ana.appendChild(e('div', { sinif: 'i-dl-kutu' }, [tablo]));
            const son = Math.max(1, Math.ceil(l.toplam / l.boyut));
            const git = function(n) { return function() { d.filtre.sayfa = n; yukle(); }; };
            ana.appendChild(e('div', { sinif: 'i-sayfa' }, [
                e('span', { metin: l.toplam + ' satır (' + (l.dosya_sayisi != null ? l.dosya_sayisi : '?') + ' dosya) · '
                    + ((l.sayfa - 1) * l.boyut + 1) + '–' + Math.min(l.toplam, l.sayfa * l.boyut) + ' gösteriliyor' }),
                son > 1 ? e('span', {}, [
                    e('button', { sinif: 'i-d kucuk', metin: '‹ Önceki', disabled: l.sayfa <= 1, onclick: git(l.sayfa - 1) }), ' ',
                    l.sayfa + ' / ' + son, ' ',
                    e('button', { sinif: 'i-d kucuk', metin: 'Sonraki ›', disabled: l.sayfa >= son, onclick: git(l.sayfa + 1) })
                ]) : null
            ]));
        }
        ana.addEventListener('scroll', acilirKaydir);
        // Yeniden çizimden sonra: yazılmakta olan başlık kutusu odağını ve açık listesini korur.
        if (d.kutu) {
            const kutu = kok.querySelector('.i-kutu-s[data-k="' + d.kutu + '"] input');
            if (kutu) { kutu.focus(); kutu.setSelectionRange(kutu.value.length, kutu.value.length); acilirCiz(); }
            else acilirKapat();
        }
        if (d.secili) panelCiz();
    }

    // ── Başlık süzgeçleri ("yaz ya da seç") ──
    // Süzgeç kutuları iki sekmede ortak: etkin sekmenin süzgeci (F), listesi (L), süzgeç tanımları (SZ).
    function tebSekmesi() { return d.sekme === 'tebligat'; }
    function F() { return tebSekmesi() ? d.teb.filtre : d.filtre; }
    function L() { return tebSekmesi() ? d.teb.liste : d.liste; }
    function SZ() { return tebSekmesi() ? TEB_SUZGEC : TUM_SUZGEC; }
    // Dosya paneli açılıp kapanınca liste baştan çizilir; kaydırma yeri korunur (kullanıcı bulgusu 21.11.2026: satıra
    // tıklayınca sayfa en üste çıkıyordu).
    function aktifCiz() {
        const eski = govde && govde.querySelector('.i-ana');
        const yer = eski ? eski.scrollTop : 0;
        const kutu = govde && govde.querySelector('.i-dl-kutu');
        const yatay = kutu ? kutu.scrollLeft : 0, dikey = kutu ? kutu.scrollTop : 0;
        const eskiPanel = govde && govde.querySelector('.i-panel');
        const panelYer = eskiPanel ? eskiPanel.scrollTop : 0;
        if (d.sekme === 'dosyalar') dlCiz(); else if (d.sekme === 'kesin') ksCiz(); else if (d.sekme === 'sorgu') sgCiz(); else if (d.sekme === 'haciz') hzCiz(); else if (tebSekmesi()) tebCiz();
        else if (d.sekme === 'bag') bagCiz(); else surecCiz();
        const yeni = govde && govde.querySelector('.i-ana');
        if (yeni) yeni.scrollTop = yer;
        const yeniKutu = govde && govde.querySelector('.i-dl-kutu');
        if (yeniKutu) { yeniKutu.scrollLeft = yatay; yeniKutu.scrollTop = dikey; }
        const yeniPanel = govde && govde.querySelector('.i-panel');
        if (yeniPanel && panelYer) yeniPanel.scrollTop = panelYer;
    }
    // Tarih aralığı süzgeçleri (sekmede olanlar etiket olarak görünür).
    const ARALIKLAR = [['acilis', 'Açılış'], ['evrak', 'Evrak tarihi'], ['islem', 'Tebliğ / iade tarihi']];
    function secenekler(k) { return (L() && L().secenekler && L().secenekler[k]) || []; }
    function suzgecBul(k) { return SZ().find(function(z) { return z.k === k; }); }
    // Seçili süzgecin ekranda görünen karşılığı (listeden seçildiyse etiketi, yazıldıysa yazının kendisi).
    // Listeden seçilen değerler (birden çok seçilebilir; süzgeçte satır sonuyla ayrılır). Yazıyla süzülüyorsa boş.
    function seciliDegerler(z) {
        const v = F()[z.k];
        if (!v || haricMi(z)) return [];
        if (z.kodlu) return v.split('\n');
        return v.charAt(0) === '=' ? v.slice(1).split('\n') : [];
    }
    // "Tümünü seç" sonra bazılarını kaldır: süzgeç "!" + hariç tutulanlar ("!" tek başına: hepsi; yalnız boş değer: "!\n").
    function haricMi(z) { return String(F()[z.k] || '').charAt(0) === '!'; }
    function haricDegerler(z) {
        if (!haricMi(z)) return [];
        const r = F()[z.k].slice(1);
        return r === '' ? [] : r === '\n' ? [''] : r.split('\n');
    }
    function haricYaz(z, liste) { return '!' + (liste.length === 1 && liste[0] === '' ? '\n' : liste.join('\n')); }
    // Listeden mi seçildi (tam değerler ya da hariç listesi); değilse yazıyla süzülüyor.
    function listedenMi(z) { const v = F()[z.k]; return !!v && (z.kodlu || v.charAt(0) === '=' || v.charAt(0) === '!'); }
    function tumunuSec(z) {
        clearTimeout(kutuZaman);
        F()[z.k] = '!';
        F().sayfa = 1;
        yukle();
    }
    function degerEtiketi(z, deger) {
        const sec = secenekler(z.k).find(function(o) { return o.deger === deger; });
        return sec ? sec.etiket : (deger || '(boş)');
    }
    function suzgecEtiketi(z) {
        const v = F()[z.k];
        if (!v) return '';
        if (haricMi(z)) { const h = haricDegerler(z); return h.length ? 'Tümü (' + h.length + ' hariç)' : 'Tümü'; }
        if (!z.kodlu && v.charAt(0) !== '=') return v;
        const s = seciliDegerler(z);
        return degerEtiketi(z, s[0]) + (s.length > 1 ? ' +' + (s.length - 1) : '');
    }
    // Açılır listede bir seçeneği seçer / bırakır; liste açık kalır, başka seçenekler de işaretlenebilir.
    function secimDegistir(z, deger) {
        if (haricMi(z)) {
            const h = haricDegerler(z);
            const j = h.indexOf(deger);
            if (j >= 0) h.splice(j, 1); else h.push(deger);
            clearTimeout(kutuZaman);
            F()[z.k] = haricYaz(z, h);
            F().sayfa = 1;
            yukle();
            return;
        }
        const s = seciliDegerler(z);
        const i = s.indexOf(deger);
        if (i >= 0) s.splice(i, 1); else s.push(deger);
        clearTimeout(kutuZaman);
        F()[z.k] = s.length ? (z.kodlu ? '' : '=') + s.join('\n') : '';
        F().sayfa = 1;
        yukle();
    }
    function suzgecUygula(k, deger) {
        clearTimeout(kutuZaman);
        F()[k] = deger;
        F().sayfa = 1;
        yukle();
    }
    function suzgecKutusu(z, yerTutucuAd) {
        const dolu = !!F()[z.k];
        const acik = d.kutu === z.k;
        const giris = e('input', { type: 'text', autocomplete: 'off', spellcheck: 'false',
            // Liste açıkken (seçim sonrası yeniden çizim) kutu boş, seçim yer tutucuda: yazı seçimin sonuna eklenmez.
            placeholder: acik && dolu ? suzgecEtiketi(z) : (yerTutucuAd ? z.ad : (z.kodlu ? 'Seçin' : 'Yazın ya da seçin')),
            'aria-label': z.ad + ' süzgeci', title: z.ad + ': ' + (z.kodlu ? 'listeden seçin' : 'yazın (içinde geçenler) ya da listeden seçin; birden çok seçilebilir'),
            value: acik ? (d.kutuYazildi ? d.kutuMetin : '') : suzgecEtiketi(z) });
        giris.addEventListener('focus', function() {
            if (d.kutu !== z.k) { d.kutu = z.k; d.kutuMetin = ''; d.kutuYazildi = false; giris.select(); }
            acilirCiz();
        });
        giris.addEventListener('input', function() {
            d.kutu = z.k; d.kutuMetin = giris.value; d.kutuYazildi = true;
            acilirCiz();
            // Listeden seçim yapılmışsa yazı yalnız açılır listeyi daraltır (seçimler kaybolmasın).
            if (z.kodlu || listedenMi(z)) return;
            // Yazarak süzme: içinde geçenler (kısa bir beklemeyle, her tuşta sorgu gitmesin).
            clearTimeout(kutuZaman);
            kutuZaman = setTimeout(function() { F()[z.k] = giris.value.trim(); F().sayfa = 1; yukle(); }, 350);
        });
        giris.addEventListener('keydown', function(ev) {
            if (ev.key === 'Escape') { ev.preventDefault(); kutuBirak(); giris.blur(); aktifCiz(); return; }
            if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') { ev.preventDefault(); imlecOynat(ev.key === 'ArrowDown' ? 1 : -1); return; }
            if (ev.key !== 'Enter') return;
            ev.preventDefault();
            const imlec = kok.querySelector('.i-acilir .sec.imlec');
            if (imlec) { imlec.dispatchEvent(new MouseEvent('mousedown', { bubbles: true })); return; }
            if (z.kodlu) {
                const ilk = gorunenSecenekler(z)[0];
                if (ilk) secimDegistir(z, ilk.deger);
            } else { const yazi = giris.value.trim(); kutuBirak(); suzgecUygula(z.k, yazi); }
        });
        giris.addEventListener('blur', function() {
            // Liste satırına basış mousedown ile işlenir; burada yalnız kutu bırakılır.
            setTimeout(function() {
                // Liste yeniden çizildiyse bu kutu artık sayfada değil (yenisi odağı aldı): dokunma.
                if (!giris.isConnected || d.kutu !== z.k || document.activeElement === giris) return;
                const yazim = d.kutuYazildi && !z.kodlu;
                kutuBirak();
                if (!yazim && kok) giris.value = suzgecEtiketi(z);
            }, 120);
        });
        return e('div', { sinif: 'i-kutu-s' + (dolu ? ' dolu' : ''), 'data-k': z.k, onclick: function(ev) { ev.stopPropagation(); } }, [
            giris,
            dolu ? e('button', { sinif: 'sil', type: 'button', metin: '✕', title: z.ad + ' süzgecini kaldır', 'aria-label': z.ad + ' süzgecini kaldır',
                onmousedown: function(ev) { ev.preventDefault(); kutuBirak(); suzgecUygula(z.k, ''); } }) : null,
            e('button', { sinif: 'ok', type: 'button', metin: '▾', tabindex: '-1', title: 'Seçenekleri göster', 'aria-label': z.ad + ' seçenekleri',
                onmousedown: function(ev) {
                    ev.preventDefault();
                    if (d.kutu === z.k && kok.querySelector('.i-acilir')) { kutuBirak(); giris.blur(); }
                    else { d.kutu = null; giris.focus(); }
                } })
        ]);
    }
    function kutuBirak() { d.kutu = null; d.kutuMetin = ''; d.kutuYazildi = false; acilirKapat(); }
    // Liste kaydırılınca açık seçenek listesi kutunun yeni yerine taşınır; kutu görünür alandan çıkınca kapanır
    // (geniş tabloda sağdaki kutuya tıklayınca tarayıcı yana kaydırıyor; eskiden liste hemen kapanıyordu).
    let kaydirZaman = 0;
    function acilirKaydir(ev) {
        if (!kok || !kok.querySelector('.i-acilir') || kaydirZaman) return;
        const ana = ev.currentTarget;
        kaydirZaman = requestAnimationFrame(function() {
            kaydirZaman = 0;
            const kap = d.kutu && kok.querySelector('.i-kutu-s[data-k="' + d.kutu + '"]');
            if (!kap) { acilirKapat(); return; }
            const r = kap.getBoundingClientRect(), a = ana.getBoundingClientRect();
            if (r.bottom < a.top || r.top > a.bottom || r.right < a.left || r.left > a.right) acilirKapat(); else acilirCiz();
        });
    }
    function acilirKapat() { if (!kok) return; const a = kok.querySelector('.i-acilir'); if (a) a.remove(); }
    // Kutuya yazılan kelimelerin hepsi etikette geçiyor mu (açılır listeyi daraltmak için).
    function yaziyaUyar(etiket) {
        const aranan = d.kutuYazildi ? trKucuk(d.kutuMetin).split(/\s+/).filter(Boolean) : [];
        const m = trKucuk(etiket);
        return aranan.every(function(a) { return m.indexOf(a) >= 0; });
    }
    function gorunenSecenekler(z) {
        return secenekler(z.k).filter(function(o) { return yaziyaUyar(o.etiket); });
    }
    function imlecOynat(yon) {
        const hepsi = Array.from(kok.querySelectorAll('.i-acilir .sec'));
        if (!hepsi.length) return;
        let i = hepsi.findIndex(function(x) { return x.classList.contains('imlec'); });
        if (i >= 0) hepsi[i].classList.remove('imlec');
        i = (i + yon + hepsi.length + (i < 0 && yon < 0 ? 1 : 0)) % hepsi.length;
        hepsi[i].classList.add('imlec');
        hepsi[i].scrollIntoView({ block: 'nearest' });
    }
    // Açık kutunun seçenek listesi: adetleriyle, yazılan metne göre daralır. Sayfanın üstünde sabit konumda
    // (tablonun köşe yuvarlaması taşanı kestiği için başlığın içine konmaz).
    function acilirCiz() {
        acilirKapat();
        const z = suzgecBul(d.kutu);
        const kap = z && kok.querySelector('.i-kutu-s[data-k="' + z.k + '"]');
        if (!kap) return;
        const secili = F()[z.k];
        const haric = haricMi(z);
        const seciler = haric ? haricDegerler(z) : seciliDegerler(z);
        const liste = gorunenSecenekler(z);
        // Seçilip (ya da hariç tutulup) listede olmayan değerler (sınırın dışında kalan ya da artık adedi olmayan) de görünsün.
        seciler.forEach(function(s) {
            const etiket = degerEtiketi(z, s);
            if (yaziyaUyar(etiket) && !liste.some(function(o) { return o.deger === s; })) liste.unshift({ deger: s, etiket: etiket, adet: null });
        });
        const kutu = e('div', { sinif: 'i-acilir', role: 'listbox', 'aria-label': z.ad, 'aria-multiselectable': 'true' });
        if (secili) kutu.appendChild(e('div', { sinif: 'sec', role: 'option',
            onmousedown: function(ev) { ev.preventDefault(); kutuBirak(); suzgecUygula(z.k, ''); } },
            [e('span', { sinif: 'ad', metin: 'Hepsi (süzgeci kaldır)' })]));
        // Tümünü seç: hepsi işaretlenir, istenmeyenler tek tek kaldırılır (süzgeç "hariç" olur).
        // Kutuya yazı yazılırken gösterilmez (yazılan metinle "hepsi" çelişir).
        const yaziyor = d.kutuYazildi && d.kutuMetin.trim();
        if (secenekler(z.k).length > 1 && !(haric && !seciler.length) && !yaziyor) kutu.appendChild(e('div', { sinif: 'sec', role: 'option',
            title: 'Hepsini işaretler; istemediklerinizin işaretini kaldırın',
            onmousedown: function(ev) { ev.preventDefault(); tumunuSec(z); } },
            [e('span', { sinif: 'kt', metin: '' }), e('span', { sinif: 'ad', metin: 'Tümünü seç' })]));
        liste.forEach(function(o) {
            const on = haric ? seciler.indexOf(o.deger) < 0 : seciler.indexOf(o.deger) >= 0;
            kutu.appendChild(e('div', { sinif: 'sec' + (on ? ' on' : ''), role: 'option', 'aria-selected': on ? 'true' : 'false',
                onmousedown: function(ev) { ev.preventDefault(); secimDegistir(z, o.deger); } },
                [e('span', { sinif: 'kt', metin: on ? '✓' : '' }), e('span', { sinif: 'ad', metin: o.etiket }),
                 e('span', { metin: o.adet === null ? '' : String(o.adet) })]));
        });
        if (!liste.length) kutu.appendChild(e('div', { sinif: 'yok', metin: secenekler(z.k).length ? 'Yazdığınıza uyan seçenek yok.' : 'Bu ölçütlerde seçenek yok.' }));
        const sinir = L() && L().secenek_siniri;
        if (sinir && secenekler(z.k).length >= sinir) kutu.appendChild(e('div', { sinif: 'yok', metin: 'En çok kullanılan ' + sinir + ' seçenek gösteriliyor; diğerleri için yazın.' }));
        kok.appendChild(kutu);
        const r = kap.getBoundingClientRect();
        const g = kutu.getBoundingClientRect();
        kutu.style.left = Math.max(8, Math.min(r.left, window.innerWidth - g.width - 8)) + 'px';
        const altta = window.innerHeight - r.bottom - 8;
        if (altta < 160 && r.top > altta) { kutu.style.maxHeight = Math.min(320, r.top - 8) + 'px'; kutu.style.bottom = (window.innerHeight - r.top + 2) + 'px'; }
        else { kutu.style.maxHeight = Math.min(320, altta) + 'px'; kutu.style.top = (r.bottom + 2) + 'px'; }
        kutu.style.minWidth = Math.max(220, r.width) + 'px';
    }

    // Seçili süzgeçler: tek satırda etiketler; tıklayınca o süzgeç kalkar.
    function seciliCiz(ana) {
        const etiketler = [];
        if (F().asama) etiketler.push(['Aşama', ASAMA_KISA[F().asama] || F().asama, function() { F().asama = ''; }]);
        ARALIKLAR.forEach(function(a) {
            const f = F(), b = f[a[0] + '_bas'], s = f[a[0] + '_son'];
            if (b || s) etiketler.push([a[1], (b ? gunMetni(b) : '…') + ' – ' + (s ? gunMetni(s) : '…'),
                function() { f[a[0] + '_bas'] = ''; f[a[0] + '_son'] = ''; }]);
        });
        SZ().forEach(function(z) {
            const v = F()[z.k];
            if (!v) return;
            const haric = haricMi(z);
            const yazi = !z.kodlu && !haric && v.charAt(0) !== '=';
            const adlar = yazi ? [] : (haric ? haricDegerler(z) : seciliDegerler(z)).map(function(s) { return degerEtiketi(z, s); });
            const metin = adlar.join(', ');
            const kisa = metin.length > 70 ? adlar[0] + ' ve ' + (adlar.length - 1) + ' seçim daha' : metin;
            etiketler.push([z.ad, yazi ? '“' + v + '” geçen' : haric ? (adlar.length ? 'tümü, hariç: ' + kisa : 'tümü') : kisa,
                            function() { F()[z.k] = ''; }]);
        });
        if (!etiketler.length) return;
        const kaldir = function(fn) { return function() { fn(); kutuBirak(); F().sayfa = 1; yukle(); }; };
        ana.appendChild(e('div', { sinif: 'i-secili' }, [e('span', { metin: 'Süzgeç:' })].concat(etiketler.map(function(x) {
            return e('button', { sinif: 'et', type: 'button', title: x[0] + ' süzgecini kaldır', onclick: kaldir(x[2]) },
                [e('span', { metin: x[0] + ':' }), e('b', { metin: x[1] }), e('i', { metin: '✕' })]);
        })).concat(etiketler.length > 1 ? [e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır',
            onclick: kaldir(function() {
                const f = F();
                if (f.asama) f.asama = '';
                ARALIKLAR.forEach(function(a) { if (a[0] + '_bas' in f) { f[a[0] + '_bas'] = ''; f[a[0] + '_son'] = ''; } });
                SZ().forEach(function(z) { F()[z.k] = ''; });
            }) })] : [])));
    }

    // ── Dosya seçimi: satırlardaki onay kutuları + "Tümünü seç" (süzgeçteki bütün dosyalar, bütün sayfalar) ──
    function secimYaz() {
        const n = d.secim.size;
        const sayac = kok && kok.querySelector('.i-secim-sayi');
        if (sayac) sayac.textContent = n ? n + ' dosya seçili' : 'Seçili dosya yok';
        const birak = kok && kok.querySelector('.i-secim-birak');
        if (birak) birak.disabled = !n;
        const hes = kok && kok.querySelector('.i-hesapla');
        if (hes) hes.textContent = 'Yeniden hesapla' + (n ? ' (' + n + ' seçili)' : '');
        if (kok) kok.querySelectorAll('input.i-dosya-sec').forEach(function(k) { k.checked = d.secim.has(Number(k.getAttribute('data-dosya'))); });
        const not = kok && kok.querySelector('.i-secim-not');
        if (not) not.textContent = n ? '· Toplu işler ve liste düğmeleri yalnız seçililere işler.' : '· Seçim yoksa toplu işler ve liste düğmeleri süzgeçtekilere işler.';
        listeCubuguYenile();
        if (d.sekme === 'dosyalar' && d.dl.onay) { d.dl.onay = null; aktifCiz(); }
        if (gtGorunsun() && !gtSuruyor()) gtCiz();
        // Tebligatlar: düğmedeki "(N seçili)" yenilenir; açık plan kutusu eski kapsamı gösterdiği için kapanır.
        if ((d.sekme === 'tebligat' || d.sekme === 'haciz') && kok) {
            const plan = kok.querySelector('.teb-plan');
            if (plan) { d.tebPlan = null; plan.remove(); }
            const dugme = kok.querySelector('.i-gt-dugme');
            if (dugme) dugme.replaceWith(gtDugme());
        }
    }
    function secimCubugu(l) {
        const toplam = l && l.dosya_sayisi != null ? l.dosya_sayisi : 0;
        const tumu = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Tümünü seç (' + toplam + ' dosya)', disabled: !toplam,
            title: 'Süzgeçteki bütün dosyaları seçer (bütün sayfalar); önceki seçime eklenir',
            onclick: async function() {
                tumu.disabled = true;
                try {
                    const idler = await istek('dosya_kimlikleri?' + listeSorgusu());
                    idler.forEach(function(x) { d.secim.add(x); });
                    secimYaz();
                } catch (x) { bildir(x.message, 'hata'); }
                tumu.disabled = false;
            } });
        return e('div', { sinif: 'i-secim', stil: 'display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:6px 0' }, [
            tumu,
            e('button', { sinif: 'i-d kucuk i-secim-birak', type: 'button', metin: 'Tümünü bırak', disabled: !d.secim.size,
                onclick: function() { d.secim.clear(); secimYaz(); } }),
            e('span', { sinif: 'i-secim-sayi alt', metin: d.secim.size ? d.secim.size + ' dosya seçili' : 'Seçili dosya yok' }),
            e('span', { sinif: 'alt', metin: '· "Toplu tarama" seçim varsa yalnız seçili, yoksa süzgeçteki dosyalara işler.' })
        ]);
    }

    // ── Borçlu satırı: künye + borçlunun bütün tebligatları (tebligat başına bir alt satır) ──
    function tebligatHucreleri(t, suzgecVar, ilk) {
        const sol = suzgecVar && !t.uyan ? ' sol' : '';
        const sinif = 'tb' + sol + (ilk ? ' t1' : '');
        const alt1 = [t.evrak_tarihi, t.elektronik ? 'E-tebligat' : (t.barkod || 'barkod yok')].filter(Boolean).join(' · ');
        const alt2 = [t.son_islem_tarihi, t.teslim_sekli].filter(Boolean).join(' · ');
        return [
            e('td', { sinif: sinif + ' tb0' }, [e('div', { metin: t.tur || 'Tebligat' }), e('div', { sinif: 'alt', metin: alt1 })]),
            e('td', { sinif: sinif }, [t.ptt_durumu ? e('div', { sinif: 'uzun', title: t.ptt_durumu, metin: t.ptt_durumu })
                                                     : e('div', { sinif: 'silik', metin: 'Henüz sorgulanmadı' }),
                                       alt2 ? e('div', { sinif: 'alt', metin: alt2 }) : null]),
            e('td', { sinif: sinif }, [mazbataHucresi(t)])
        ];
    }
    // Kesinleşme hücresi (tebligat başına). Tabloda borçludan hemen sonra, Takip aşamasından önce durur.
    function kesinlesmeHucresi(t, suzgecVar, ilk) {
        const sinif = 'tb kes' + (suzgecVar && !t.uyan ? ' sol' : '') + (ilk ? ' t1' : '');
        return e('td', { sinif: sinif }, [t.kesinlesme ? e('span', { metin: t.kesinlesme })
            : e('span', { sinif: 'silik', metin: '—', title: t.kesinlesme_neden || (t.kesinlesme_yok ? 'Bu tebligat türünde kesinleşme yok' : 'Henüz hesaplanmadı') })]);
    }
    function borcluGovdesi(s) {
        const suzgecVar = !!(d.filtre.tur || d.filtre.teblig || d.filtre.mazbata);
        // Süzgece uyan tebligatlar öne alınır; ardından kesinleşme taşıyanlar (ödeme / tahliye emri): Kesinleşme
        // sütunu tebligat başınadır, sonradan gelen banka yazıları ödeme emrini "+N tebligat daha" altına itip
        // sütunu boş gösteriyordu (kullanıcı bulgusu 20.11.2026, İzmir 10. İcra 2026/7574). Sıra içinde yeniden eskiye kalır.
        const hepsi = (s.tebligatlar || []).slice().sort(function(a, b) {
            return (suzgecVar ? (b.uyan ? 1 : 0) - (a.uyan ? 1 : 0) : 0) || (b.kesinlesme || b.kesinlesme_neden ? 1 : 0) - (a.kesinlesme || a.kesinlesme_neden ? 1 : 0);
        });
        const tumu = !!d.tumTebligat[s.bag];
        const gorunen = tumu ? hepsi : hepsi.slice(0, TEBLIGAT_GORUNEN);
        const fazla = hepsi.length - TEBLIGAT_GORUNEN;
        const satirSayisi = Math.max(1, gorunen.length) + (fazla > 0 ? 1 : 0);
        const secKutu = e('input', { type: 'checkbox', sinif: 'i-dosya-sec', 'data-dosya': String(s.dosya), checked: d.secim.has(s.dosya),
            'aria-label': 'Dosyayı seç: ' + s.birim + ' ' + s.dosya_no, stil: 'margin:2px 8px 0 0;flex:none',
            onclick: function(ev) { ev.stopPropagation(); } });
        secKutu.addEventListener('change', function() {
            if (secKutu.checked) d.secim.add(s.dosya); else d.secim.delete(s.dosya);
            secimYaz();
        });
        const kunye = [
            e('td', { rowspan: String(satirSayisi) }, [e('div', { stil: 'display:flex;align-items:flex-start' }, [secKutu, e('div', { metin: s.birim })])]),
            e('td', { rowspan: String(satirSayisi) }, [e('div', { sinif: 'dno', metin: s.dosya_no }),
                e('div', { sinif: 'alt', metin: [s.dosya_tur, s.acilis_tarihi ? 'açılış ' + gunMetni(s.acilis_tarihi) : ''].filter(Boolean).join(' · ') }),
                s.acik ? null : e('div', { sinif: 'alt', metin: s.dosya_durumu || 'Kapalı' })]),
            e('td', { rowspan: String(satirSayisi), metin: s.alacakli || '—' }),
            e('td', { rowspan: String(satirSayisi) }, s.bag == null ? [e('span', { sinif: 'silik', metin: 'Borçlu kaydı yok' })]
                : [s.borclu, s.uyapta_gorulmedi ? e('div', { sinif: 'uyari', metin: 'UYAP\'ta görülmedi' }) : null])
        ];
        // Takip aşaması dosya boyunca tek hücre; Kesinleşme (tebligat başına) ondan önce gelir. Sonraki satırlarda
        // tarayıcı rowspan'lı sütunları atlar, Kesinleşme yine 5. sütuna düşer.
        const asamaHucre = e('td', { rowspan: String(satirSayisi) }, s.bag == null ? [] : [chip(s.asama, s.asama_tarihi)]);
        const govdeEl = e('tbody', { sinif: 'tik' + (d.secili && d.secili.id === s.dosya ? ' sec' : ''), onclick: function() { dosyaAc(s.dosya); } });
        if (!gorunen.length) {
            // Tebligatsız borçluda itiraz / durdurma gibi borçlu kesinleşmesi yine görünür.
            govdeEl.appendChild(e('tr', {}, kunye.concat([e('td', { sinif: 'tb kes t1', metin: s.kesinlesme || '—' }), asamaHucre,
                e('td', { colspan: '3', sinif: 'tb t1 tb0 silik',
                    metin: s.bag == null ? 'Dosyanın tarafları henüz taranmadı' : 'Bu borçluya gönderilmiş tebligat kaydı yok' })])));
        } else {
            gorunen.forEach(function(t, i) {
                const kes = kesinlesmeHucresi(t, suzgecVar, i === 0);
                govdeEl.appendChild(e('tr', { sinif: i ? 'ek' : '' },
                    (i ? [kes] : kunye.concat([kes, asamaHucre])).concat(tebligatHucreleri(t, suzgecVar, i === 0))));
            });
        }
        if (fazla > 0) {
            // Kesinleşme sütunu (5.) boş, düğme tebligat sütunlarını (7–9) kaplar; arada Takip aşamasının rowspan'ı var.
            govdeEl.appendChild(e('tr', { sinif: 'ek' }, [e('td', { sinif: 'tb kes' }), e('td', { colspan: '3', sinif: 'tb' }, [e('button', { sinif: 'i-dahasi', type: 'button',
                metin: tumu ? 'Daha az göster' : '+' + fazla + ' tebligat daha',
                title: tumu ? '' : 'Bu borçlunun bütün tebligatlarını göster (' + hepsi.length + ')',
                onclick: function(ev) { ev.stopPropagation(); if (tumu) delete d.tumTebligat[s.bag]; else d.tumTebligat[s.bag] = true; surecCiz(); } })])]));
        }
        return govdeEl;
    }

    // ── UYAP'tan güncelleme ──
    // İstekler ofis bilgisayarından, sırayla ve yavaş hızla UYAP'a gider (icra_guncelle.rs). Sayfa yalnız başlatır,
    // izler, durdurur ve doğrulama (captcha) çıkarsa kullanıcıya çözdürür.
    const GT_UC = '/__uyap_agent__/icra_guncelle';
    const GT_SON = ['bitti', 'hata', 'iptal'];
    // Sözlük (29.11.2026; kullanıcı: "düğmelerin adları ve yaptıkları iş çok karışık"): fiil başına tek anlam.
    //   "UYAP'tan al"  : dosyanın bilgisini UYAP'tan büro kayıtlarına getirir (UYAP'ta bir şey değişmez, sorgu hakkı harcanmaz)
    //   "sorgula"      : borçlu ya da barkod hakkında bir kuruma sorar ("PTT'de sorgula", "Mernis adresini sorgula", "Banka sorgula")
    //   "gönder"       : UYAP'a e-imzalı talep yollar (geri alınamaz)
    //   "yeniden hesapla": kayıtlı veriden hesaplar, UYAP'a gitmez
    // Aynı iş her sekmede aynı adı taşır; adlar bu iki sabitten gelir (düğme, kutu başlığı, ilerleme, sonuç).
    const GT_ASAMA = { liste: 'Açık dosyalar UYAP\'tan listeleniyor', arama: 'Dosyalar UYAP\'ta aranıyor', kunye: 'Dosya bilgileri kaydediliyor', taraf: 'Taraflar ve borçlu kimlikleri alınıyor',
                       kapanan: 'Kapanan dosyalar kontrol ediliyor', tebligat: 'Tebligatlar alınıyor (evrak listesi, tebligat belgesi, PTT)',
                       ptt: 'Barkodlar PTT\'de sorgulanıyor', takip: 'Takip türleri alınıyor', takip_listesi: 'UYAP takip türü listesi alınıyor',
                       hesap: 'Kesinleşme ve takip aşamaları yeniden hesaplanıyor', bitti: 'Bitti', sorgu: 'Borçlu sorguları yapılıyor',
                       kesinlesme: 'Kesinleşme durumu UYAP\'tan alınıyor', talep: 'Kesinleştirme talepleri hazırlanıyor, e-imzalanıyor ve gönderiliyor',
                       mernis: 'Mernis adresleri sorgulanıyor ve ilk tebligat adresiyle karşılaştırılıyor',
                       yeniden_teblig: 'Yeniden tebliğ talepleri hazırlanıyor, e-imzalanıyor ve gönderiliyor (ücretli)' };
    // İşin adı (sonuç satırı: "Son işlem: …").
    const GT_TUR = { liste: 'Yeni ve kapanan dosyalar', taraf: 'Eksik taraflar', tebligat: 'Tebligatlar', ptt: 'PTT sorgusu',
                     takip: 'Eksik takip türleri', takip_listesi: 'Takip türü listesi', hepsi: 'Yeni ve kapanan dosyalar, eksik taraflar ve takip türleri',
                     kesinlesme: 'Kesinleşme durumu', kesinlestirme_talebi: 'Kesinleştirme talepleri',
                     mernis: 'Mernis sorgusu', yeniden_teblig: 'Yeniden tebliğ talepleri', sorgu: 'Sorgu sırası', haciz: 'Haciz durumu' };
    // İş sürerken başlık (her işe "güncelleniyor" denmez: gönderim, sorgu ve alma ayrı işlerdir).
    const GT_SUREN = { liste: 'Yeni ve kapanan dosyalar UYAP\'tan alınıyor', taraf: 'Eksik taraflar UYAP\'tan alınıyor',
                       takip: 'Eksik takip türleri UYAP\'tan alınıyor', hepsi: 'Dosyalar, eksik taraflar ve takip türleri UYAP\'tan alınıyor',
                       tebligat: 'Tebligatlar UYAP\'tan alınıyor', ptt: 'Barkodlar PTT\'de sorgulanıyor',
                       takip_listesi: 'Takip türü listesi UYAP\'tan alınıyor', kesinlesme: 'Kesinleşme durumu UYAP\'tan alınıyor',
                       kesinlestirme_talebi: 'Kesinleştirme talepleri gönderiliyor', mernis: 'Mernis adresleri sorgulanıyor',
                       yeniden_teblig: 'Yeniden tebliğ talepleri gönderiliyor (ücretli)', sorgu: 'Sıradaki sorgular yapılıyor',
                       haciz: 'Haciz durumu UYAP\'tan alınıyor' };
    const SUREN_IS_IPUCU = 'Süren bir toplu işlem var; bitince kullanılabilir.';
    const MESAI_UYARISI = 'Mesai saatindesiniz: bu işlem büronun UYAP\'taki çalışmasını yavaşlatabilir. 18:00\'den sonra başlatmanız önerilir.';
    // Kutunun adı: Süreçler eski adını korur (o sekme sonra elden geçecek).
    function gtKutuAdi() { return d.sekme === 'surec' ? 'Toplu tarama (UYAP)' : 'Toplu işlem'; }
    const GT_KESIN = ['kesinlesme', 'kesinlestirme_talebi', 'mernis', 'yeniden_teblig'];
    let gtZaman = null, tsYukleniyor = null;
    function gtSuruyor() { return !!(d.gt && GT_SON.indexOf(d.gt.durum) < 0); }
    function gtGorunsun() { return d.gtAcik || gtSuruyor(); }
    async function gtIstek(yol, govde) {
        let r;
        try {
            r = await cuFetch(GT_UC + yol, govde === undefined
                ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin',
                    headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
        const j = await cuJson(r);
        if (j.error || j.ok === false) throw new Error(j.error || 'İşlem yapılamadı.');
        return j.tarama || null;
    }
    // Tarama sürerken yazılan dosyalar listede görünsün: sayaçlar değişince liste sessizce yenilenir
    // (en çok 10 sn'de bir). Kullanıcı başlık kutusunda yazıyor ya da bir alana odaklanmışsa beklenir;
    // kaydırma yeri korunur.
    const CANLI_ARA_MS = 10000;
    let canliIz = '', canliSon = 0, canliSuruyor = false;
    async function canliYenile(t) {
        const iz = [t.yazilan, t.taraf_cekilen, t.kapandi, t.yeni_dosya, t.teb_yazilan].join('/');
        if (iz === canliIz || canliSuruyor || t.captcha || !govde || d.sekme !== 'surec' || d.kutu) return;
        if (Date.now() - canliSon < CANLI_ARA_MS) return;
        const odak = document.activeElement;
        if (odak && kok && kok.contains(odak) && /^(INPUT|SELECT|TEXTAREA)$/.test(odak.tagName)) return;
        canliSuruyor = true;
        try {
            const sonuc = await Promise.all([istek('ozet'), istek('borclular?' + listeSorgusu())]);
            if (!govde || d.sekme !== 'surec' || d.kutu) return;
            const ana = govde.querySelector('.i-ana');
            const yer = ana ? ana.scrollTop : 0;
            d.ozet = sonuc[0]; d.liste = sonuc[1];
            durumYaz();
            surecCiz();
            const yeniAna = govde.querySelector('.i-ana');
            if (yeniAna) yeniAna.scrollTop = yer;
            canliIz = iz;
        } catch (x) {
            // sessiz: bir sonraki yoklamada yeniden denenir
        } finally {
            canliSon = Date.now(); canliSuruyor = false;
        }
    }
    // Süren taramayı izler (2 sn'de bir); bitince liste ve özet yenilenir.
    async function gtYokla(ilk) {
        clearTimeout(gtZaman);
        let t;
        try { t = await gtIstek(''); }
        catch (x) { if (!ilk && gtSuruyor()) gtZaman = setTimeout(gtYokla, 10000); return; }
        const onceSuruyordu = gtSuruyor();
        d.gt = t;
        if (t && t.mod === 'ara' && GT_SON.indexOf(t.durum) >= 0 && d.dl && d.dl.ara && !d.dl.ara.sonuc) { araSonucuAl(t); araCiz(); }
        if (gtSuruyor()) gtZaman = setTimeout(gtYokla, 2000);
        if (onceSuruyordu && !gtSuruyor()) { d.gtAcik = true; canliIz = ''; yukle(); if (d.secili) dosyaAc(d.secili.id); return; }
        gtCiz();
        if (gtSuruyor()) { canliYenile(t); sgCanliYenile(t); }
    }
    function gtCiz() {
        if (!kok) return;
        const dugme = kok.querySelector('.i-gt-dugme');
        if (dugme) dugme.replaceWith(gtDugme());
        const eski = kok.querySelector('.i-gt');
        // Doğrulama kutusu açıkken yeniden çizilmez (kullanıcının çözdüğü kutu kaybolmasın).
        if (eski && d.gt && d.gt.captcha && eski.getAttribute('data-captcha') === String(d.gt.captcha.n)) return;
        if (!gtGorunsun()) { if (eski) eski.remove(); return; }
        const yeni = gtPaneli();
        if (eski) { eski.replaceWith(yeni); return; }
        const arac = kok.querySelector('.i-arac') || kok.querySelector('.i-bilgi');
        if (arac) arac.after(yeni);
    }
    function gtDugme() {
        const t = d.gt, suruyor = gtSuruyor();
        const yuzde = suruyor && t.toplam ? Math.min(100, Math.round(t.i * 100 / t.toplam)) : null;
        // Tebligatlar: düğme işi adıyla söyler ve önce plan kutusunu açar (kapsam, istek sayısı, süre). Süreçler eski kutuyu açar.
        if (d.sekme === 'tebligat') {
            return e('button', { sinif: 'i-d i-gt-dugme m-ek ana', type: 'button', 'aria-expanded': d.tebPlan ? 'true' : 'false',
                metin: suruyor ? 'İşlem sürüyor' + (yuzde != null ? ' · %' + yuzde : '…')
                               : 'Tebligatları UYAP\'tan al…' + (d.secim.size ? ' (' + d.secim.size + ' seçili)' : ''),
                title: suruyor ? 'Süren toplu işlemin ilerlemesini gösterir'
                    : 'Tebligat evrakları UYAP\'tan alınır, barkodlar PTT\'de sorgulanır. Seçim varsa yalnız seçili dosyalar, yoksa süzgeçteki dosyalar işlenir. Başlamadan önce istek sayısı ve süre gösterilir.',
                onclick: tebPlanAc });
        }
        const metin = suruyor ? 'Taranıyor' + (yuzde != null ? ' · %' + yuzde : '…') : 'Toplu tarama';
        return e('button', { sinif: 'i-d i-gt-dugme m-ek' + (suruyor ? ' ana' : ''), type: 'button', metin: metin,
            title: 'UYAP\'taki açık icra dosyalarını büro veritabanına alır: dosya listesi, taraf ya da tebligat bilgileri',
            onclick: function() { d.gtAcik = gtSuruyor() ? true : !d.gtAcik; gtCiz(); if (d.gtAcik) gtYokla(true); } });
    }
    function mesaiMi() {
        const s = new Date(), gun = s.getDay(), dk = s.getHours() * 60 + s.getMinutes();
        return gun >= 1 && gun <= 5 && dk >= 8 * 60 + 30 && dk < 18 * 60;
    }
    function sureMetni(sn) {
        if (sn == null) return '';
        if (sn < 60) return '1 dakikadan az';
        const dk = Math.round(sn / 60);
        return dk < 60 ? '≈ ' + dk + ' dk' : '≈ ' + Math.floor(dk / 60) + ' sa ' + (dk % 60) + ' dk';
    }
    function gtPaneli() {
        const t = d.gt;
        const kutu = e('div', { sinif: 'i-gt', role: 'region', 'aria-label': 'Toplu işlem' });
        kutu.appendChild(e('div', { sinif: 'i-gt-ust' }, [e('b', { metin: gtKutuAdi() }), e('div', { sinif: 'i-bosluk' }),
            gtSuruyor() ? null : e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kapat', onclick: function() { d.gtAcik = false; gtCiz(); } })]));
        if (gtSuruyor()) { gtSurenCiz(kutu, t); return kutu; }
        if (t) gtSonucCiz(kutu, t);
        // Başlatma düğmeleri her sekmenin kendi araç çubuğunda (önce tahmin, sonra "Başlat"); burada yalnız ilerleme ve
        // sonuç. Süreçler eski başlatma formunu korur.
        if (d.sekme === 'surec') gtFormCiz(kutu, t);
        return kutu;
    }
    function gtTurAdi(t) { return (t && GT_TUR[t.mod]) || GT_TUR.liste; }
    function gtSurenCiz(kutu, t) {
        kutu.appendChild(e('div', { stil: 'font-weight:600', metin: (GT_SUREN[t.mod] || gtTurAdi(t) + ' alınıyor')
            + (t.kapsam ? ' — ' + t.kapsam : '') }));
        // Haciz durumu tebligat adımını paylaşır (aynı evrak listesi): aşama adı ikisini de söyler.
        kutu.appendChild(e('div', { metin: (t.mod === 'haciz' && t.asama === 'tebligat' ? 'Evrak listeleri, tebligatlar ve haciz belgeleri alınıyor' : GT_ASAMA[t.asama]) || t.asama }));
        kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: t.mesaj || '' }));
        if (t.toplam) {
            kutu.appendChild(e('div', { sinif: 'i-gt-cubuk', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': String(t.toplam), 'aria-valuenow': String(t.i) },
                [e('i', { stil: 'width:' + Math.min(100, t.i * 100 / t.toplam).toFixed(1) + '%' })]));
        }
        const parcalar = [];
        if (t.toplam) parcalar.push(t.i + ' / ' + t.toplam);
        if (t.kalan_sn != null) parcalar.push('kalan ' + sureMetni(t.kalan_sn));
        if (t.mola_kalan_sn != null) parcalar.push('UYAP\'ı yormamak için ara: ' + t.mola_kalan_sn + ' sn');
        if (t.mod !== 'ptt' && t.mod !== 'takip_listesi' && t.mod !== 'sorgu' && GT_KESIN.indexOf(t.mod) < 0) parcalar.push(t.alinan + ' dosya alındı', t.yeni_dosya + ' yeni');
        if (t.mod === 'sorgu') parcalar.push(sayi(t.sorgu_yapilan) + ' sorgu yapıldı');
        if (t.mod === 'kesinlesme') parcalar.push(t.kes_dosya + ' dosyanın kesinleşme durumu alındı', t.kes_kesinlesen + ' borçlu UYAP\'ta kesinleşmiş');
        if (t.mod === 'kesinlestirme_talebi') {
            parcalar.push(t.talep_gonderilen + ' talep gönderildi');
            if (t.talep_kesinlesmis) parcalar.push(t.talep_kesinlesmis + ' borçlu zaten kesinleşmiş');
            if (t.talep_atlanan + t.talep_hatasi) parcalar.push((t.talep_atlanan + t.talep_hatasi) + ' gönderilemedi');
        }
        if (t.mod === 'mernis') {
            parcalar.push(t.mer_sorulan + ' Mernis sorgusu' + (t.mer_onbellek ? ', ' + t.mer_onbellek + ' önceki sorgudan' : ''));
            parcalar.push(t.mer_uygun + ' uygun (21/2)', t.mer_farkli + ' farklı adres', t.mer_elle + ' elle incelenmeli');
            if (t.mer_hata) parcalar.push(t.mer_hata + ' sorgulanamadı');
        }
        if (t.mod === 'yeniden_teblig') {
            parcalar.push(t.yt_gonderilen + ' talep gönderildi (≈ ' + sayi(t.yt_tutar) + ' TL)');
            if (t.yt_atlanan + t.yt_hatasi) parcalar.push((t.yt_atlanan + t.yt_hatasi) + ' gönderilmedi');
        }
        if (t.takip_okunan || t.takip_okunamayan) parcalar.push(t.takip_okunan + ' dosyanın takip türü alındı' + (t.takip_okunamayan ? ' (' + t.takip_okunamayan + ' alınamadı)' : ''));
        if (t.taraf_cekilen) parcalar.push(t.taraf_cekilen + ' dosyanın tarafları / borçlu kimlikleri alındı');
        if (t.kapandi) parcalar.push(t.kapandi + ' kapandı');
        if (t.mod === 'haciz') {
            const sorunlu = (t.hz_okunamayan || 0) + (t.hz_alinamayan || 0);
            parcalar.push(sayi(t.hz_okunan || 0) + ' haciz belgesi okundu' + (sorunlu ? ' (' + sayi(sorunlu) + ' okunamadı / alınamadı)' : ''));
        }
        if (t.mod === 'tebligat' || t.mod === 'ptt' || t.mod === 'haciz') {
            if (t.pdf_indirilen) parcalar.push(t.pdf_indirilen + ' tebligat belgesi');
            if (t.ptt_sorulan) parcalar.push(t.ptt_sorulan + ' PTT sorgusu');
            parcalar.push(t.teb_yazilan + ' tebligat kaydedildi (' + t.teb_yeni + ' yeni, ' + t.teb_degisen + ' durumu değişti)');
            if (t.ptt_kapandi) parcalar.push('PTT yanıt vermiyor; PTT sorgusu bu sefer yapılmadı');
        }
        kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: parcalar.join(' · ') }));
        if (t.captcha) gtCaptchaCiz(kutu, t);
        if (t.uyarilar && t.uyarilar.length) {
            kutu.appendChild(e('ul', { sinif: 'i-gt-uyarilar' }, t.uyarilar.slice(-5).map(function(u) { return e('li', { metin: u }); })));
        }
        const dur = e('button', { sinif: 'i-d tehlike', type: 'button', metin: 'Durdur', stil: 'margin-top:8px',
            onclick: async function() {
                dur.disabled = true;
                try { d.gt = await gtIstek('/' + t.id + '/iptal', {}); } catch (x) { bildir(x.message, 'hata'); }
                gtYokla();
            } });
        kutu.appendChild(dur);
    }
    function gtSonucCiz(kutu, t) {
        const ad = 'Son işlem: ' + gtTurAdi(t) + ({ bitti: ' — tamamlandı', iptal: ' — durduruldu', hata: ' — hatayla bitti' }[t.durum] || '');
        kutu.appendChild(e('div', { stil: 'font-weight:600', metin: ad + (t.kapsam ? ' (' + t.kapsam + ')' : '') }));
        if (t.mesaj) kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: t.mesaj }));
        if (t.guncelleme_id && t.degisiklik) kutu.appendChild(degisimOzeti(t.guncelleme_id, t.degisiklik));
        if (t.rapor && t.rapor.length) kutu.appendChild(e('ul', { sinif: 'i-gt-rapor' }, t.rapor.map(function(s) { return e('li', { metin: s }); })));
        if (t.uyarilar && t.uyarilar.length) {
            kutu.appendChild(e('details', {}, [e('summary', { metin: t.uyari_sayisi + ' uyarı / not' + (t.uyari_sayisi > t.uyarilar.length ? ' (son ' + t.uyarilar.length + ')' : '') }),
                e('ul', { sinif: 'i-gt-uyarilar' }, t.uyarilar.map(function(u) { return e('li', { metin: u }); }))]));
        }
    }
    // ── Güncelleme değişiklikleri (1.12.2026, kullanıcı isteği; sunucu: src/icra_degisiklik.rs) ──
    // UYAP'tan alan her iş bir güncelleme kaydı açar; işin bulduğu farklar (kapanan / yeni dosya, eklenen taraf, yeni
    // tebligat, PTT durumu, UYAP'ta kesinleşme, talep sonucu, sorgu sonucu, hesaplanan durumlar) o kayda bağlanır. İş
    // bitince sonuç kutusunda özet ve "Değişiklikleri göster" durur; sekmenin araç bandındaki "Son değişiklikler" aynı
    // pencereyi sonradan da açar (program yeniden başlasa da). Pencere yalnız büro veritabanından okur.
    const DEGISIM_TURLERI = { dosyalar: ['liste', 'taraf', 'takip', 'hepsi'], tebligat: ['tebligat', 'ptt'],
                              kesin: ['kesinlesme', 'kesinlestirme_talebi', 'mernis', 'yeniden_teblig'], sorgu: ['sorgu'], haciz: ['haciz'] };
    function degisimOzetMetni(oz) { return (oz.turler || []).map(function(x) { return x.etiket + ' ' + sayi(x.adet); }).join(' · '); }
    function degisimOzeti(id, oz) {
        if (!oz.olay) return e('div', { sinif: 'i-gt-not i-degisim-ozet', metin: 'Bu güncellemede değişiklik bulunmadı.' });
        return e('div', { sinif: 'i-degisim-ozet' }, [
            e('div', {}, [e('b', { metin: 'Bu güncellemede ' + sayi(oz.dosya) + ' dosyada ' + sayi(oz.olay) + ' değişiklik: ' }), e('span', { metin: degisimOzetMetni(oz) })]),
            e('button', { sinif: 'i-d ana kucuk', type: 'button', metin: 'Değişiklikleri göster', title: 'Değişen dosyaları ve neyin değiştiğini listeler (UYAP\'a istek atmaz)',
                onclick: function() { degisimAc(id); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Dosya Listesi\'nde süz', title: 'Dosya Listesi yalnız bu güncellemede değişen ' + sayi(oz.dosya) + ' dosyayı gösterir',
                onclick: function() {
                    const t = d.gt && d.gt.guncelleme_id === id ? d.gt : null, b = t && t.baslangic ? new Date(t.baslangic * 1000) : null;
                    const iki = function(n) { return String(n).padStart(2, '0'); };
                    degisimListede(id, (b ? iki(b.getDate()) + '.' + iki(b.getMonth() + 1) + '.' + b.getFullYear() + ' ' + iki(b.getHours()) + ':' + iki(b.getMinutes()) + ' · ' : '') + gtTurAdi(t));
                } })]);
    }
    function degisimTarihi(z) { return z ? gunMetni(z) + ' ' + z.slice(11, 16) : ''; }
    // Güncellemede değişen dosyaları Dosya Listesi'nde süzer (açık ve kapalı birlikte; öteki süzgeçler korunur).
    function degisimListede(id, ad) {
        const pen = kok && kok.querySelector('.i-degisim-ortu');
        if (pen) pen.remove();
        d.dl.guncelleme = { id: id, ad: ad || ('güncelleme ' + id) };
        d.dl.filtre.durum = '';
        d.dl.filtre.sayfa = 1;
        sekmeAc('dosyalar');
    }
    // id: açılacak güncelleme (yoksa sekmenin türlerindeki en son güncelleme).
    async function degisimAc(id) {
        const turler = DEGISIM_TURLERI[d.sekme] || [];
        let liste = [];
        try { liste = await istek('guncellemeler?adet=20' + (turler.length ? '&tur=' + turler.join(',') : '')); } catch (x) { bildir(x.message, 'hata'); return; }
        if (!id) {
            if (!liste.length) { bildir('Bu sekmenin işleriyle henüz bir güncelleme yapılmadı; değişiklik kaydı yok.'); return; }
            id = liste[0].id;
        }
        const eski = kok && kok.querySelector('.i-degisim-ortu');
        if (eski) eski.remove();
        const ortu = e('div', { sinif: 'i-ortu i-degisim-ortu', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Güncelleme değişiklikleri', tabindex: '-1' });
        const kapat = function() { ortu.remove(); };
        ortu.addEventListener('mousedown', function(ev) { if (ev.target === ortu) kapat(); });
        // Önde dosya penceresi varsa Esc önce onu kapatır.
        ortu.addEventListener('keydown', function(ev) { if (ev.key === 'Escape' && !document.getElementById('cu-dp')) { ev.stopPropagation(); kapat(); } });
        const pencere = e('div', { sinif: 'i-pencere i-degisim' });
        ortu.appendChild(pencere);
        kok.appendChild(ortu);
        const st = { id: id, tur: '' };
        const ciz = async function() {
            bos(pencere);
            const sec = e('select', { 'aria-label': 'Güncelleme seçin' }, liste.map(function(g) {
                return e('option', { value: String(g.id), selected: g.id === st.id,
                    metin: degisimTarihi(g.baslangic) + ' · ' + (GT_TUR[g.tur] || g.tur) + ' · ' + (g.olay ? sayi(g.olay) + ' değişiklik' : 'değişiklik yok') });
            }));
            if (!liste.some(function(g) { return g.id === st.id; })) sec.insertBefore(e('option', { value: String(st.id), selected: true, metin: 'Güncelleme ' + st.id }), sec.firstChild);
            sec.addEventListener('change', function() { st.id = Number(sec.value); st.tur = ''; ciz(); });
            pencere.appendChild(e('div', { sinif: 'i-gt-ust' }, [e('b', { metin: 'Güncelleme değişiklikleri' }), sec, e('div', { sinif: 'i-bosluk' }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kapat', onclick: kapat })]));
            const ic = e('div', { sinif: 'i-pencere-ic' }, [e('div', { sinif: 'silik', metin: 'Yükleniyor…' })]);
            pencere.appendChild(ic);
            let v;
            try { v = await istek('guncelleme?id=' + st.id); } catch (x) { bos(ic); ic.appendChild(e('div', { sinif: 'i-gt-uyari', metin: x.message })); return; }
            if (!pencere.isConnected) return;
            bos(ic);
            ic.appendChild(e('div', { sinif: 'i-gt-not', metin: [(GT_TUR[v.tur] || v.tur) + (v.kapsam ? ' (' + v.kapsam + ')' : ''),
                degisimTarihi(v.baslangic) + (v.bitis ? ' – ' + v.bitis.slice(11, 16) : ' – sürüyor'), v.mesaj].filter(Boolean).join(' · ') }));
            if (!v.olaylar.length) { ic.appendChild(e('div', { sinif: 'i-bilgi', metin: 'Bu güncellemede değişiklik bulunmadı.' })); return; }
            // Tür düğmeleri: değişiklik türüne göre daraltır (sütun başlığındaki süzgeçler de çalışır).
            ic.appendChild(e('div', { sinif: 'i-degisim-turler', role: 'group', 'aria-label': 'Değişiklik türü' },
                [['', 'Tümü', v.ozet.olay]].concat(v.ozet.turler.map(function(x) { return [x.tur, x.etiket, x.adet]; })).map(function(x) {
                    return e('button', { sinif: 'i-d kucuk' + (st.tur === x[0] ? ' on' : ''), type: 'button', 'aria-pressed': st.tur === x[0] ? 'true' : 'false',
                        metin: x[1] + ' ' + sayi(x[2]), onclick: function() { st.tur = x[0]; tabloCiz(); ic.querySelectorAll('.i-degisim-turler button').forEach(function(b, i) {
                            const on = (i === 0 ? '' : v.ozet.turler[i - 1].tur) === st.tur; b.classList.toggle('on', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); }); } });
                })));
            const yer = e('div', {});
            ic.appendChild(yer);
            const sutunlar = [
                { ad: 'İcra Dairesi', m: function(r) { return r.birim; } },
                { ad: 'Dosya No', m: function(r) { return r.dosya_no; }, h: function(r) { return e('span', { sinif: 'dno', metin: r.dosya_no }); } },
                { ad: 'Taraf', m: function(r) { return r.taraf; } },
                { ad: 'Değişiklik', m: function(r) { return r.tur_etiket; } },
                { ad: 'Önce', m: function(r) { return r.eski; } },
                { ad: 'Şimdi', m: function(r) { return r.yeni; }, h: function(r) { return e('b', { metin: r.yeni || '—' }); } },
                { ad: 'Ayrıntı', m: function(r) { return r.aciklama; } }];
            const tabloCiz = function() {
                bos(yer);
                const satirlar = st.tur ? v.olaylar.filter(function(r) { return r.tur === st.tur; }) : v.olaylar;
                yer.appendChild(dpTablo('degisim', sutunlar, satirlar, { tikla: function(r) { dpAc(r.dosya); }, ipucu: 'Dosya penceresini aç' }));
            };
            tabloCiz();
            ic.appendChild(e('div', { sinif: 'i-degisim-alt' }, [
                e('span', { sinif: 'i-gt-not', metin: 'Satıra tıklayınca dosya penceresi açılır; dosyanın bütün geçmişi orada "Ne oldu → Dosya geçmişi" bölümündedir.'
                    + (v.kesik ? ' Çok değişiklik var: ilk 5.000 satır gösteriliyor.' : '') }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Dosya Listesi\'nde süz (' + sayi(v.ozet.dosya) + ' dosya)',
                    title: 'Dosya Listesi yalnız bu güncellemede değişen dosyaları gösterir; liste üzerinde öteki işlemler yapılabilir',
                    onclick: function() { degisimListede(v.id, degisimTarihi(v.baslangic) + ' · ' + (GT_TUR[v.tur] || v.tur)); } })]));
        };
        await ciz();
        ortu.focus();
    }
    // Toplu taramanın dosyaları: seçim varsa seçili dosyalar, yoksa açık sekmenin süzgecindeki bütün dosyalar (bütün sayfalar).
    async function gtKapsamIdleri() {
        const l = seciliListe();
        const ek = l ? ' ("' + l.ad + '" listesi içinde)' : '';
        if (d.secim.size) return { secim: true, ek: '', ad: 'Satırlarda seçili dosyalar', idler: Array.from(d.secim) };
        if (d.sekme === 'surec') return { secim: false, ek: ek, ad: 'Süreçler süzgecindeki dosyalar' + ek, idler: await istek('dosya_kimlikleri?' + listeSorgusu()) };
        if (d.sekme === 'tebligat') return { secim: false, ek: ek, ad: 'Tebligatlar süzgecindeki dosyalar' + ek, idler: await istek('tebligat_dosya_kimlikleri?' + tebSorgusu(true)) };
        throw new Error('Bu işlem bu sekmede yapılmaz; Süreçler ya da Tebligatlar sekmesine geçin.');
    }
    // "seçili 12 dosya" / "süzgeçteki 340 dosya ("Bankalar" listesi içinde)": başlatma kutularının başlığında.
    function kapsamMetni(k) {
        if (k.kapsam === 'liste') return '"' + k.liste + '" listesindeki ' + sayi(k.idler.length) + ' dosya';
        return (k.secim ? 'seçili ' : 'süzgeçteki ') + sayi(k.idler.length) + ' dosya' + (k.ek || '');
    }
    // Plan kutusunda kapsam seçimi (yalnız liste seçiliyken ve satır seçimi yokken).
    function planKapsamSecici(p) {
        if (!p.listeIdler) return null;
        const sec = function(kapsam) {
            if (p.kapsam === kapsam) return;
            p.kapsam = kapsam; p.idler = kapsam === 'liste' ? p.listeIdler : p.suzIdler; p.t = null;
            aktifCiz(); if (p.idler.length) planTahminAl(p);
        };
        const r = function(kapsam, metin) {
            const k = e('input', { type: 'radio', name: 'plan-kapsam' });
            k.checked = p.kapsam === kapsam;
            k.addEventListener('change', function() { if (k.checked) sec(kapsam); });
            return e('label', { stil: 'display:flex;gap:6px;align-items:flex-start;cursor:pointer;padding:2px 0' }, [k, e('span', { metin: metin })]);
        };
        return e('div', { sinif: 'i-gt-not', role: 'radiogroup', 'aria-label': 'Hangi dosyalar', stil: 'color:var(--i-yazi);margin-bottom:8px' }, [
            r('liste', '"' + p.liste + '" listesindeki bütün dosyalar (' + sayi(p.listeIdler.length) + '): bu sekmede satırı olmayanlar da. Kapalı ve pasif dosyalar hariç.'),
            r('suzgec', 'Yalnız bu sekmede süzgeçte görünen dosyalar (' + sayi(p.suzIdler.length) + ')')]);
    }
    function gtFormCiz(kutu, t) {
        const f = d.gtForm;
        kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'margin-top:6px',
            metin: 'İstekler ofis bilgisayarından sırayla ve yavaş gider; sayfayı kapatsanız da sürer.' }));
        // Kapsam (kullanıcı kuralı 23.11.2026): seçim varsa yalnız seçili dosyalar, yoksa bu sekmenin süzgecindeki
        // dosyalar. Süzgeç dışındaki hiçbir dosyaya istek gitmez; daire / tarih kapsamı yok (süzgeçle daraltılır).
        const kapsamMetni = e('b', { sinif: 'i-gt-not', metin: '…' });
        kutu.appendChild(e('div', { sinif: 'i-gt-form' }, [e('span', { sinif: 'i-gt-not', metin: 'Kapsam:' }), kapsamMetni]));
        gtKapsamIdleri().then(function(k) {
            kapsamMetni.textContent = k.ad + ' (' + k.idler.length + ' dosya)' + (k.idler.length ? '' : ' — işlem yapılacak dosya yok');
        }).catch(function(x) { kapsamMetni.textContent = x.message; });
        const baslat = function(mod, dugme) {
            return async function() {
                dugme.disabled = true;
                const govde = { mod: mod };
                if (mod === 'tebligat') govde.ptt = !!f.ptt;
                try {
                    // "Dosya listesini güncelle" UYAP'tan tek bir açık dosya listesi alır (dosya dosya istek yok); kapsamsız.
                    if (mod !== 'liste') {
                        const k = await gtKapsamIdleri();
                        if (!k.idler.length) { bildir('Seçili ya da süzgeçte dosya yok; UYAP\'a istek gitmedi.'); dugme.disabled = false; return; }
                        govde.dosyalar = k.idler;
                        govde.suzgecten = !k.secim;
                    }
                    d.gt = await gtIstek('', govde);
                    gtYokla();
                } catch (x) { bildir(x.message, 'hata'); dugme.disabled = false; }
            };
        };
        const liste = e('button', { sinif: 'i-d ana', type: 'button', metin: 'Açık dosya listesini UYAP\'tan al',
            title: 'UYAP\'taki açık dosyaların listesi (tek liste): yeni dosyalar eklenir, kapanan dosyalar işaretlenir. Süzgeçten bağımsızdır; taraf ve tebligat istenmez.' });
        liste.addEventListener('click', baslat('liste', liste));
        const taraf = e('button', { sinif: 'i-d', type: 'button', metin: 'Taraf bilgilerini güncelle',
            title: 'Yalnız tarafı ya da borçlu TCKN / vergi no\'su eksik dosyalar sorgulanır' });
        taraf.addEventListener('click', baslat('taraf', taraf));
        const takip = e('button', { sinif: 'i-d', type: 'button', metin: 'Takip türü bilgisi',
            title: 'Takip türü, yolu ve şekli henüz okunmamış dosyalar sorgulanır (dosya başına 1 istek). Kesinleşme süresi buna göre seçilir.' });
        takip.addEventListener('click', baslat('takip', takip));
        kutu.appendChild(e('div', { sinif: 'i-gt-form' }, [liste, taraf, takip]));
        const tebligat = e('button', { sinif: 'i-d', type: 'button', metin: 'Tebligat bilgilerini güncelle',
            title: 'Her dosyanın tebligat evrakları: barkod, tür, mazbata ve (seçiliyse) PTT durumu. Barkodu bilinen evrakın belgesi yeniden indirilmez.' });
        tebligat.addEventListener('click', baslat('tebligat', tebligat));
        const pttK = e('input', { type: 'checkbox', 'aria-label': 'PTT durumunu da sorgula' });
        pttK.checked = !!f.ptt;
        pttK.addEventListener('change', function() { f.ptt = pttK.checked; });
        const yalnizPtt = e('button', { sinif: 'i-d', type: 'button', metin: 'Yalnız PTT',
            title: 'UYAP\'a gitmeden, kayıtlı ve sonucu kesinleşmemiş barkodların PTT durumunu sorgular' });
        yalnizPtt.addEventListener('click', baslat('ptt', yalnizPtt));
        kutu.appendChild(e('div', { sinif: 'i-gt-form' }, [tebligat,
            e('label', { sinif: 'i-gt-not' }, [pttK, ' PTT durumunu da sorgula']), yalnizPtt]));
        kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'margin-top:6px',
            metin: 'Taraf bilgileri dosya başına 1–2, takip türü 1, tebligat bilgileri 2–4 istek atar (~3 sn arayla); çok dosyada saatler sürebilir; önce süzgeçle ya da seçimle daraltın. Takip türü bir kez okunur; dosya listesi güncellemesi yeni dosyaların takip türünü kendisi alır. PTT sorgusu barkod başına ~10 sn sürer.' }));
        if (mesaiMi()) {
            kutu.appendChild(e('div', { sinif: 'i-gt-uyari', role: 'note', metin: MESAI_UYARISI }));
        }
    }
    // Güvenlik doğrulaması: UYAP'ın kendi Turnstile site anahtarıyla, kullanıcı çözer (Gerekçeli Kararlar paneliyle aynı).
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
    // onEk: '' (toplu tarama) ya da '/dosya' (tek dosya işi); sonra: çözümden sonra yoklayan işlev.
    function gtCaptchaCiz(kutu, t, onEk, sonra) {
        const c = t.captcha;
        kutu.setAttribute('data-captcha', String(c.n));
        const yer = e('div', { stil: 'margin-top:6px;min-height:65px' });
        const cevap = async function(jeton) {
            try {
                const yeni = await gtIstek((onEk || '') + '/' + t.id + '/captcha', { token: jeton });
                if (!onEk) d.gt = yeni;
            } catch (x) { bildir(x.message, 'hata'); }
            kutu.removeAttribute('data-captcha');
            (sonra || gtYokla)();
        };
        kutu.appendChild(e('div', { sinif: 'i-gt-uyari', metin: c.mesaj || 'UYAP güvenlik doğrulaması istiyor.' }));
        kutu.appendChild(yer);
        kutu.appendChild(e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Yeniden dene', onclick: function() { cevap(null); } }));
        tsYukle().then(function(ts) {
            ts.render(yer, { sitekey: c.site_key, callback: cevap,
                'error-callback': function(kod) {
                    yer.appendChild(e('div', { sinif: 'i-gt-uyari', metin: 'Güvenlik doğrulaması açılamadı (kod: ' + kod + '). Biraz bekleyip "Yeniden dene"ye basın.' }));
                    return true;
                } });
        }).catch(function(x) { yer.appendChild(e('div', { sinif: 'i-gt-uyari', metin: 'Güvenlik doğrulaması açılamadı (' + x.message + ').' })); });
    }

    // ── Dosya paneli ──
    async function dosyaAc(id) {
        try {
            const v = await istek('dosya?id=' + id);
            const g = await istek('gecmis?dosya=' + id);
            // Dava dosyası (15.12.2026): borçlu / haciz / maaş verisi yok; duruşma, süre, karar ve UYAP ayrıntısı
            // Dava Takip ucundan (dava_api.rs "dosya"). Okunamazsa pencere yine açılır, Nedir'de hata yazar.
            if (davaMi(v.kunye)) {
                let dv;
                try { dv = await istek('is/dava_dosya?id=' + id); } catch (x) { dv = { hata: x.message }; }
                d.secili = { id: id, veri: v, gecmis: g, sorgu: null, haciz: null, maas: null, dava: dv };
                if (!d.dp || d.dp.id !== id) { dpAc(id); return; }
                aktifCiz();
                return;
            }
            // Borçlu sorguları ve borçlu işlem durumları (borclu_sorgu, 28.11.2026); okunamazsa panel yine açılır.
            let sg = null;
            try { sg = await istek('borclu_sorgulari?dosya=' + id); } catch (x) {}
            // Haciz adımları (icra_haciz_liste::dosya_ayrintisi, 29.11.2026): kartın "Haciz" sekmesi.
            let hz = null;
            try { hz = await istek('haciz_dosya?dosya=' + id); } catch (x) {}
            // Maaş haczi (maas_haczi.rs, 30.11.2026): borçlunun SGK işverenleri ve bu dosyada o işverene maaş haczi gitmiş mi.
            let mh = null;
            try { mh = await istek('maas_haczi?dosya=' + id); } catch (x) {}
            d.secili = { id: id, veri: v, gecmis: g, sorgu: sg, haciz: hz, maas: mh };
            // 13.12.2026 (kullanıcı: "üç büro penceresine gerek yok"): ara panel kaldırıldı; satıra tıklayınca doğrudan
            // dosya penceresi (Nedir / Ne oldu / Ne yapılacak) açılır. Pencere zaten bu dosyadaysa yalnız yeniden çizilir.
            if (!d.dp || d.dp.id !== id) { dpAc(id); return; }
            aktifCiz();
        } catch (x) { bildir(x.message, 'hata'); }
    }
    async function seciliyiTazele() {
        if (!d.secili) return;
        const id = d.secili.id;
        await dosyaAc(id);
        if (d.sekme !== 'surec') { yukle(); return; }
        try {
            const sonuc = await Promise.all([istek('ozet'), istek('borclular?' + listeSorgusu())]);
            d.ozet = sonuc[0]; d.liste = sonuc[1];
            durumYaz(); surecCiz();
        } catch (x) {}
    }

    async function uyaptaAc(kart) {
        if (!window.__uyapTazeKart || !window.__uyapKartiAcDogrudan) { bildir('Dosya kartı bu sayfadan açılamıyor.'); return; }
        // Sayfa kapanmaz: kart üstünde açılır, kart küçültülünce / kapatılınca kullanıcı buraya döner.
        if (!document.getElementById('searchId')) {
            history.pushState({}, '', '/');
            window.dispatchEvent(new PopStateEvent('popstate', { state: {} }));
            const bas = Date.now();
            while (!document.getElementById('searchId') && Date.now() - bas < 8000) await new Promise(function(r) { setTimeout(r, 150); });
            if (!document.getElementById('searchId')) { bildir('UYAP ana sayfası açılamadı.'); return; }
        }
        // Çok avukatlı oturum (14.12.2026): dosya kendi avukatının oturumunda aranıp açılır (UYAP her avukata yalnız
        // kendi dosyalarını verir). Avukat değişirse çerez yazılır; sayfa yenilenmez (bu sayfa açık kalsın).
        if (window.CU && window.CU.avukat) {
            const av = await window.CU.avukat.dosyaIcin({ birim_id: kart.birimId, dosya_no: kart.dosyaNo }, false);
            if (av === null) return;
            if (av && window.CU.avukat.gec(av, false)) {
                const a = window.CU.avukat.bul(av);
                bildir('UYAP ekranı ' + (a ? (a.etiket || a.ad) : 'dosyanın avukatı') + ' oturumuna geçti.');
            }
        }
        bildir('Dosya UYAP\'ta aranıyor…');
        const t = await window.__uyapTazeKart(kart).catch(function() { return null; });
        if (!t || !t.dosyaId) { bildir('Dosya UYAP\'ta bulunamadı: ' + kart.birimAdi + ' ' + kart.dosyaNo); return; }
        if (window.__uyapDosyaAnahtari) icradanAcilan.add(window.__uyapDosyaAnahtari(t));
        if (!window.__uyapKartiAcDogrudan(t)) bildir('Dosya kartı açılamadı (UYAP sayfası değişmiş olabilir).');
    }

    // ── Dosya panelinden tek dosya güncellemesi: künye (dosya no, durum), taraflar, tebligatlar (tümü ya da seçilenler).
    // Toplu taramayı beklemez; istek sayısı az, sonuç birkaç saniyede gelir. (icra_guncelle.rs Mod::Dosya)
    let dosyaIsZaman = null;
    function dosyaIsSuruyor(id) { const x = d.dosyaIs; return !!(x && x.dosya === id && x.t && GT_SON.indexOf(x.t.durum) < 0); }
    // "Dosyayı UYAP'tan al" (pencere başlığı, Ne yapılacak, panel; 13.12.2026): önce hangi parçaların alınacağı sorulur
    // (UYAP kartındaki "Büroda güncelle" ile aynı seçim kutusu, buroya_ekle.js; seçim ortak hatırlanır). Döner: iş başladı mı.
    async function dosyaAlSor(k) {
        const B = window.__cuBuroyaEkle;
        if (dosyaIsSuruyor(k.id)) { bildir('Bu dosyada süren bir işlem var; bitince yeniden deneyin.'); return false; }
        if (!B || !B.sor) { await dosyaGuncelle(k.id, { taraf: true, tebligat: true, kesinlesme: true }); return true; }
        const sec = await B.sor({ baslik: 'Dosyayı UYAP\'tan al', dosya: [k.birim, k.dosya_no].filter(Boolean).join(' ') });
        if (!sec) return false;
        const govde = B.istekGovdesi({}, sec);
        delete govde.ekle; delete govde.kart;
        if (!Object.keys(govde).some(function(a) { return !!govde[a]; })) { bildir('Hiçbir parça seçilmedi.'); return false; }
        await dosyaGuncelle(k.id, govde);
        return true;
    }
    async function dosyaGuncelle(id, govde) {
        // Aynı dosyada süren iş varken ikincisi başlatılmaz: sunucu süren işi döndürür, yeni istek sessizce yutulur
        // (ör. "Banka sorgula" sürerken "Araç sorgula": araç sorgusu hiç yapılmazdı).
        if (dosyaIsSuruyor(id)) { bildir('Bu dosyada süren bir işlem var; bitince yeniden deneyin.'); return; }
        // İşin ilerleme / sonuç kutusu yalnız işi başlatan kartta görünür (dosya penceresi; 01.12.2026).
        if (d.dp && d.dp.id === id) d.dp.isKarti = govde.talep || govde.talep_turleri ? 'talep' : govde.odeme || govde.odeme_listesi ? 'odeme' : govde.banka_haczi ? 'banka' : govde.alacak_haczi ? 'alacak' : govde.varlik_haczi ? 'varlik' : null;
        try {
            const t = await gtIstek('/dosya', Object.assign({ dosya: id }, govde));
            d.dosyaIs = { dosya: id, t: t,
                baslik: govde.maas_haczi ? 'Maaş haczi talebi gönderiliyor…' : govde.varlik_haczi ? (govde.varlik_haczi.onizleme ? 'Haciz talebi hazırlanıyor (göndermeden)…' : 'Haciz talebi gönderiliyor…') : govde.alacak_haczi ? (govde.alacak_haczi.onizleme ? 'Alacak haczi talebi hazırlanıyor (göndermeden)…' : 'Alacak haczi talebi gönderiliyor…') : govde.sorgu ? 'Borçlu sorgusu yapılıyor…' : govde.taraf ? 'Dosya UYAP\'tan alınıyor…' : govde.mali ? 'Dosya hesabı ve tahsilatlar UYAP\'tan alınıyor…' : 'Tebligatlar UYAP\'tan alınıyor…' };
            dosyaIsCizYerinde();
            dosyaIsYokla();
        } catch (x) { bildir(x.message, 'hata'); }
    }
    async function dosyaIsYokla() {
        clearTimeout(dosyaIsZaman);
        const x = d.dosyaIs;
        if (!x || !x.t) return;
        let t;
        try { t = await gtIstek('/dosya/' + x.t.id); }
        catch (er) { if (d.dosyaIs === x) dosyaIsZaman = setTimeout(dosyaIsYokla, 5000); return; }
        if (d.dosyaIs !== x) return;
        x.t = t;
        if (GT_SON.indexOf(t.durum) < 0) { dosyaIsZaman = setTimeout(dosyaIsYokla, 1500); dosyaIsCizYerinde(); return; }
        bildir(t.mesaj || 'Bitti.', t.durum === 'bitti' ? 'tamam' : t.durum === 'hata' ? 'hata' : undefined);
        if (d.dp && d.dp.id === x.dosya && t.mali_alindi) dpMaliAl(x.dosya);
        // Talep türleri ve mahkeme ödeme kalemleri işin sonucunda gelir; pencere açıkken tutulur (01.12.2026).
        if (d.dp && d.dp.id === x.dosya && t.talep_turleri && t.talep_turleri.turler) d.dp.talepTurleri = t.talep_turleri;
        if (d.dp && d.dp.id === x.dosya && 'odeme_kalemleri' in t && (t.odeme_kalemleri || (x.t && /ödendi/.test(t.mesaj || '')))) {
            d.dp.odemeKalemleri = t.odeme_kalemleri || null; d.dp.odemeSecim = {};
        }
        if (d.secili && d.secili.id === x.dosya) { if (d.tebSecim) d.tebSecim.liste = []; seciliyiTazele(); }
        else dosyaIsCizYerinde();
    }
    function dosyaIsCizYerinde() {
        const eski = kok && kok.querySelector('.i-dosya-is');
        if (!eski || !d.secili) return;
        const x = d.dosyaIs;
        // Doğrulama kutusu açıkken yeniden çizilmez (çözülen kutu kaybolmasın).
        if (x && x.t && x.t.captcha && eski.getAttribute('data-captcha') === String(x.t.captcha.n)) return;
        eski.replaceWith(dosyaIsKutusu(d.secili.id));
        const dugme = kok.querySelector('.i-dosya-guncelle');
        if (dugme) dugme.disabled = dosyaIsSuruyor(d.secili.id);
        const teb = kok.querySelector('.i-dosya-teb');
        if (teb) teb.disabled = dosyaIsSuruyor(d.secili.id);
        // Borçlu sorgu düğmeleri de iş sürerken kapalı (iş bitince panel yeniden çizilir, eski hâllerine döner).
        if (dosyaIsSuruyor(d.secili.id)) kok.querySelectorAll('.i-panel .i-sorgu button').forEach(function(b) { b.disabled = true; });
    }
    function dosyaIsKutusu(id) {
        const x = d.dosyaIs;
        const kutu = e('div', { sinif: 'i-dosya-is' });
        if (!x || x.dosya !== id || !x.t) return kutu;
        const t = x.t;
        kutu.classList.add('i-gt');
        kutu.setAttribute('role', 'status');
        if (GT_SON.indexOf(t.durum) < 0) {
            kutu.appendChild(e('div', { stil: 'font-weight:600', metin: x.baslik || (t.dosya_kesinlesme ? 'Dosya UYAP\'tan alınıyor…' : 'Tebligatlar UYAP\'tan alınıyor…') }));
            kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: t.mesaj || '' }));
            if (t.captcha) gtCaptchaCiz(kutu, t, '/dosya', dosyaIsYokla);
            kutu.appendChild(e('button', { sinif: 'i-d kucuk tehlike', type: 'button', metin: 'Durdur', stil: 'margin-top:6px',
                onclick: async function() { try { await gtIstek('/dosya/' + t.id + '/iptal', {}); } catch (er) { bildir(er.message); } dosyaIsYokla(); } }));
            return kutu;
        }
        kutu.appendChild(e('div', { stil: 'display:flex;gap:8px;align-items:flex-start' }, [
            e('div', { stil: 'flex:1;font-weight:600', metin: t.mesaj || '' }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kapat', onclick: function() { d.dosyaIs = null; dosyaIsCizYerinde(); } })]));
        if (t.rapor && t.rapor.length) kutu.appendChild(e('ul', { sinif: 'i-gt-rapor' }, t.rapor.map(function(r) { return e('li', { metin: r }); })));
        if (t.uyarilar && t.uyarilar.length) {
            kutu.appendChild(e('details', {}, [e('summary', { metin: t.uyari_sayisi + ' uyarı / not' }),
                e('ul', { sinif: 'i-gt-uyarilar' }, t.uyarilar.map(function(u) { return e('li', { metin: u }); }))]));
        }
        if (t.durum === 'bitti' && (t.talep_adaylari || []).length) kutu.appendChild(panelTalepKutusu(x));
        return kutu;
    }
    // "Dosyayı UYAP'tan al" sonunda kesinleştirilebilir borçlular: talep yalnız onayla gider (Mod::Talep, e-imzalı;
    // göndermeden hemen önce UYAP'ta kesinleşmiş mi diye yeniden bakılır). Toplu bir UYAP işi sürerken gönderilmez
    // (iki iş aynı anda e-imza kartını kullanamaz).
    function panelTalepKutusu(x) {
        const adaylar = x.t.talep_adaylari;
        if (!x.talepSecim) x.talepSecim = adaylar.map(function(a) { return a.bag; });
        const kutu = e('div', { sinif: 'i-panel-talep', role: 'region', 'aria-label': 'Kesinleştirme talebi', stil: 'margin-top:10px;border-top:1px solid var(--i-kenar);padding-top:10px' });
        kutu.appendChild(e('div', { stil: 'font-weight:600;margin-bottom:4px', metin: 'Kesinleştirme talebi' }));
        if (x.talepDurum === 'gonderildi') {
            kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'Talep gönderimi başladı; ilerleme ve sonuç yukarıdaki "Toplu işlem" kutusunda görünür.' }));
            return kutu;
        }
        kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: adaylar.length + ' borçlunun kesinleşme süresi dolmuş, mazbatası dönmüş ve UYAP\'ta kesinleşmemiş:' }));
        adaylar.forEach(function(a) {
            const k = e('input', { type: 'checkbox', checked: x.talepSecim.indexOf(a.bag) >= 0, stil: 'margin:2px 8px 0 0', 'aria-label': 'Talep gönderilecek: ' + a.borclu });
            k.addEventListener('change', function() {
                const i = x.talepSecim.indexOf(a.bag);
                if (k.checked && i < 0) x.talepSecim.push(a.bag);
                if (!k.checked && i >= 0) x.talepSecim.splice(i, 1);
                dosyaIsCizYerinde();
            });
            kutu.appendChild(e('label', { stil: 'display:flex;align-items:flex-start;cursor:pointer;margin:3px 0' },
                [k, e('span', { metin: a.borclu + (a.grup === 'talep_sonucsuz' ? ' (önceki talepten sonra kesinleşme görülmedi)' : '') })]));
        });
        kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'Her talep UYAP\'ta hazırlanır, takılı e-imza kartıyla imzalanır ve gönderilir; gönderilen talep geri alınamaz. Göndermeden hemen önce borçlunun UYAP\'ta kesinleşmiş olup olmadığına yeniden bakılır.' }));
        const mesgul = gtSuruyor();
        if (mesgul) kutu.appendChild(e('div', { sinif: 'i-gt-uyari', role: 'note', metin: 'Süren bir toplu işlem var; bitince buradan gönderebilirsiniz.' }));
        const n = x.talepSecim.length;
        kutu.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'E-imzala ve gönder (' + n + ' borçlu)', disabled: mesgul || !n || x.talepDurum === 'gidiyor',
                onclick: function() { panelTalepGonder(x); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { x.t.talep_adaylari = []; dosyaIsCizYerinde(); } })
        ]));
        return kutu;
    }
    async function panelTalepGonder(x) {
        const mesgulUyari = function() { bildir('Süren bir toplu işlem var; bitince buradan gönderebilirsiniz.'); x.talepDurum = null; dosyaIsCizYerinde(); };
        x.talepDurum = 'gidiyor';
        dosyaIsCizYerinde();
        try {
            // Başlatma ucu süren bir toplu iş varsa onu döndürür: önce sorulur, talep o işle karışmaz.
            const aktif = await gtIstek('');
            if (aktif && GT_SON.indexOf(aktif.durum) < 0) { d.gt = aktif; mesgulUyari(); return; }
            const t = await gtIstek('', { mod: 'kesinlestirme_talebi', dosyalar: [x.dosya], borclular: x.talepSecim.slice() });
            if (!t || t.mod !== 'kesinlestirme_talebi') { d.gt = t; mesgulUyari(); return; }
            x.talepDurum = 'gonderildi';
            d.gt = t;
            d.gtAcik = true;
            gtYokla();
        } catch (er) { x.talepDurum = null; bildir(er.message); }
        dosyaIsCizYerinde();
    }

    // ── Dosya penceresi (30.11.2026; 1. aşama; plan notu docs/claude-notlar/hafiza/dosya-penceresi.md) ──
    // Tam ekran, üç sekme. Nedir: UYAP'ın Dosya Bilgileri, Dosya Tarafları ve Dosya Hesabı sekmelerinin karşılığı +
    // büronun dosya / borçlu durumu. Ne oldu: programın topladığı sonuçlar, alt alta açılır bölümler (kapalıyken tek satır
    // özet; dikkat isteyen açık gelir). Ne yapılacak: işler (iş listesi 4. aşamada). Açılınca UYAP'a istek atmaz (tek istisna: evrak listesi DP_LISTE_TAZE_DK'dan eskiyse 2 istekle tazelenir, dpEvraklarAl): panelin
    // zaten okuduğu veri (dosya, gecmis, borclu_sorgulari, haciz_dosya) ve kayıtlı dosya bağları.
    function dpAc(id) {
        const no = d.secili && d.secili.id === id ? d.secili.veri.kunye.dosya_no : '';
        d.dp = { id: id, no: no, sekme: 'nedir', acik: {}, kaydir: 0, tablolar: {}, baglar: null, mali: null, maliPlan: false, notlar: null, notTaslak: null, notKaydediliyor: false, notHata: '',
                 isler: null, isBen: null, isHata: '', isPencere: null, seritAcik: false, kucuk: false, evraklar: null };
        aktifCiz();
        gorevGuncelle(true);
        dpBaglariAl(id);
        dpMaliAl(id);
        dpEvraklarAl(id);
        dpNotlarAl(id);
        dpIslerAl(d.dp);
    }
    // İletişim notları (3. aşama; icra_iletisim.rs). Kullanıcı kararı 30.11.2026: not silinemez ve düzeltilemez.
    async function dpNotlarAl(id) {
        let n;
        try { n = await istek('iletisim_notlari?dosya=' + id); } catch (x) { n = { hata: x.message }; }
        if (d.dp && d.dp.id === id) { d.dp.notlar = n; aktifCiz(); }
    }
    function dpSimdi() {
        const t = new Date(), iki = function(x) { return String(x).padStart(2, '0'); };
        return t.getFullYear() + '-' + iki(t.getMonth() + 1) + '-' + iki(t.getDate()) + 'T' + iki(t.getHours()) + ':' + iki(t.getMinutes());
    }
    const DP_SEKIL = { telefon: 'Telefon', yuz_yuze: 'Yüz yüze', eposta: 'E-posta', whatsapp: 'WhatsApp', diger: 'Diğer' };
    function dpNotFormu(ic, v) {
        const dp = d.dp, n = dp.notlar;
        if (!dp.notTaslak) dp.notTaslak = { zaman: dpSimdi(), sekil: 'telefon', gorusulen: '', telefon: '', gorusen: (n && n.ben && n.ben.ad) || '', metin: '' };
        const t = dp.notTaslak, kod = 'dp-not-' + dp.id;
        // Taslak, notlar okunmadan açıldıysa "görüşmeyi yapan" sonradan oturumdaki kişiyle dolar.
        if (!t.gorusen && n && n.ben && n.ben.ad && !t.elle) t.gorusen = n.ben.ad;
        const alan = function(ad, etiket, girdi) { girdi.id = kod + '-' + ad; return e('label', { sinif: 'dp-nf-alan', for: girdi.id }, [e('span', { metin: etiket }), girdi]); };
        const yaz = function(ad) { return function(ev) { t[ad] = ev.target.value; if (ad === 'gorusen') t.elle = true; if (ad === 'gorusulen') telListesi(); }; };
        const sekil = e('select', { onchange: yaz('sekil') }, Object.keys(DP_SEKIL).map(function(x) { return e('option', { value: x, metin: DP_SEKIL[x], selected: x === t.sekil }); }));
        // Görüşülen: dosyanın tarafları öneri olarak (yazılabilir de); görüşmeyi yapan: büro kullanıcıları (varsayılan: ben).
        const taraflar = (v.taraflar || []).map(function(x) { return x.ad + (x.rol_etiket ? ' (' + x.rol_etiket + ')' : ''); });
        const listeT = e('datalist', { id: kod + '-taraflar' }, taraflar.map(function(x) { return e('option', { value: x }); }));
        // Telefon: görüşülen dosyanın bir tarafıysa onun kayıtlı numaraları öneri olur; yazılan numara ona kendiliğinden eklenir.
        const eslesen = function() { return (v.taraflar || []).find(function(x) { return t.gorusulen === x.ad + (x.rol_etiket ? ' (' + x.rol_etiket + ')' : ''); }); };
        const listeTel = e('datalist', { id: kod + '-telefonlar' });
        const telListesi = function() {
            const x = eslesen();
            listeTel.replaceChildren.apply(listeTel, ((x && x.telefonlar) || []).map(function(p) { return e('option', { value: p.metin, label: [p.aciklama, p.ulasilamiyor ? 'ulaşılamıyor' : ''].filter(Boolean).join(' · ') || null }); }));
        };
        telListesi();
        const listeK = e('datalist', { id: kod + '-kullanicilar' }, ((n && n.kullanicilar) || []).map(function(x) { return e('option', { value: x.ad }); }));
        const metin = e('textarea', { rows: 3, maxlength: 20000, placeholder: 'Görüşmede ne konuşuldu?', oninput: yaz('metin') });
        metin.value = t.metin;
        const hataKutu = e('div', { sinif: 'dp-nf-hata', role: 'alert', metin: dp.notHata || '' });
        const kaydet = async function() {
            if (dp.notKaydediliyor) return;
            const hataYaz = function(m) { dp.notHata = m; hataKutu.textContent = m; };
            if (!t.metin.trim()) { hataYaz('Not boş olamaz.'); metin.focus(); return; }
            if (!t.zaman) { hataYaz('Tarih ve saat girin.'); return; }
            if (t.odeme && (!t.odemeGun || !String(t.odemeTutar || '').trim())) { hataYaz('Ödeme sözünün gününü ve tutarını girin.'); return; }
            if (t.isAta && (!String(t.isBaslik || '').trim() || !t.isGun)) { hataYaz('Atanacak işin başlığını ve son gününü girin.'); return; }
            // Görüşülen bir borçluysa iş o borçluya bağlanır.
            const borclu = (v.taraflar || []).find(function(x) { return x.rol === 'borclu' && t.gorusulen === x.ad + (x.rol_etiket ? ' (' + x.rol_etiket + ')' : ''); });
            const taraf = eslesen();
            const govde = { dosya: dp.id, zaman: t.zaman, sekil: t.sekil, gorusulen: t.gorusulen, gorusen: t.gorusen, metin: t.metin, taraf_id: borclu ? borclu.bag : null,
                            telefon: t.telefon || '', taraf_bag: taraf ? taraf.bag : null };
            if (t.odeme) govde.odeme = { tarih: t.odemeGun, tutar: t.odemeTutar };
            if (t.isAta) govde.is = { baslik: t.isBaslik, son_tarih: t.isGun, sorumlu_id: t.isSorumlu || null };
            dp.notKaydediliyor = true; dp.notHata = ''; aktifCiz();
            try {
                const r = await istek('iletisim_notu', govde);
                if (d.dp !== dp) return;
                dp.notTaslak = null;
                bildir('İletişim notu kaydedildi' + (r && r.odeme_gorev ? '; ödeme sözü İş Listesi\'ne yazıldı' : '') + (r && r.gorev ? '; iş atandı' : '') + (r && r.telefon_eklendi ? '; numara tarafın telefonlarına eklendi' : '') + '.');
                if (r && r.telefon_eklendi) seciliyiTazele();
                dp.notKaydediliyor = false;
                if (r && (r.odeme_gorev || r.gorev)) dpIslerAl(dp);
                await dpNotlarAl(dp.id);
                return;
            } catch (x) { dp.notHata = x.message; }
            dp.notKaydediliyor = false;
            if (d.dp === dp) aktifCiz();
        };
        ic.appendChild(e('div', { sinif: 'dp-nf' }, [
            e('div', { sinif: 'dp-alt-baslik', metin: 'Yeni iletişim notu' }),
            e('div', { sinif: 'dp-nf-satir' }, [
                alan('zaman', 'Tarih ve saat', e('input', { type: 'datetime-local', value: t.zaman, max: dpSimdi(), required: true, oninput: yaz('zaman') })),
                alan('sekil', 'Görüşme şekli', sekil),
                alan('gorusulen', 'Görüşülen', e('input', { type: 'text', value: t.gorusulen, list: listeT.id, maxlength: 300, placeholder: 'Taraf seçin ya da ad yazın', oninput: yaz('gorusulen') })),
                alan('telefon', 'Telefon', e('input', { type: 'tel', value: t.telefon || '', list: listeTel.id, maxlength: 25, placeholder: 'İsteğe bağlı', oninput: yaz('telefon') })),
                alan('gorusen', 'Görüşmeyi yapan', e('input', { type: 'text', value: t.gorusen, list: listeK.id, maxlength: 200, oninput: yaz('gorusen') })),
                listeT, listeTel, listeK]),
            alan('metin', 'Not', metin),
            dpNotEkleri(t, n, kod),
            hataKutu,
            e('div', { sinif: 'dp-nf-alt' }, [
                e('button', { sinif: 'i-d ana kucuk', type: 'button', metin: dp.notKaydediliyor ? 'Kaydediliyor…' : 'Notu kaydet', disabled: dp.notKaydediliyor, onclick: kaydet }),
                e('span', { sinif: 'dp-not', metin: 'Kaydedilen not silinemez ve değiştirilemez; yanlışlık olursa yeni not ekleyin. Ödeme sözü ve iş İş Listesi\'ne yazılır. UYAP\'a istek gitmez.' })])
        ]));
    }
    // Not formunun ek kısmı: ödeme sözü (ayrı iş listesi kalemi, "Ödeme Sözü" etiketi; son günü söz günü) ve nottan iş ata.
    function dpNotEkleri(t, n, kod) {
        const kap = e('div', { sinif: 'dp-nf-ek' });
        const kutu = function(ad, etiket, acik, ipucu) {
            return e('label', { sinif: 'dp-nf-sec', title: ipucu }, [e('input', { type: 'checkbox', checked: acik, id: kod + '-' + ad,
                onchange: function(ev) { t[ad] = ev.target.checked; if (ad === 'isAta' && t.isAta && !t.isGun) t.isGun = dpErtesi(''); aktifCiz(); } }), e('span', { metin: etiket })]);
        };
        const alan = function(ad, etiket, girdi) { girdi.id = kod + '-' + ad; return e('label', { sinif: 'dp-nf-alan', for: girdi.id }, [e('span', { metin: etiket }), girdi]); };
        const yaz = function(ad) { return function(ev) { t[ad] = ev.target.value; }; };
        kap.appendChild(e('div', { sinif: 'dp-nf-secler' }, [
            kutu('odeme', 'Ödeme sözü verdi', !!t.odeme, 'Söz günü ve tutarıyla "Ödeme Sözü" etiketli iş açılır; son günü söz günüdür'),
            kutu('isAta', 'Bu nottan iş ata', !!t.isAta, 'Notla birlikte bu dosyaya iş açılır')]));
        if (t.odeme) kap.appendChild(e('div', { sinif: 'dp-nf-satir2' }, [
            alan('odemeGun', 'Söz günü', e('input', { type: 'date', value: t.odemeGun || '', oninput: yaz('odemeGun') })),
            alan('odemeTutar', 'Tutar (TL)', e('input', { type: 'text', inputmode: 'decimal', value: t.odemeTutar || '', placeholder: 'ör. 5.000,00', maxlength: 20, oninput: yaz('odemeTutar') }))]));
        if (t.isAta) {
            const kisiler = (n && n.kullanicilar) || [];
            const ben = n && n.ben;
            if (t.isSorumlu === undefined) t.isSorumlu = ben ? ben.id : null;
            if (t.isBaslik === undefined) t.isBaslik = 'Borçlu aranacak';
            kap.appendChild(e('div', { sinif: 'dp-nf-satir2' }, [
                alan('isBaslik', 'İş', e('input', { type: 'text', value: t.isBaslik, maxlength: 300, oninput: yaz('isBaslik') })),
                alan('isGun', 'Son gün', e('input', { type: 'date', value: t.isGun || '', oninput: yaz('isGun') })),
                alan('isSorumlu', 'Sorumlu', e('select', { onchange: function(ev) { t.isSorumlu = Number(ev.target.value) || null; } },
                    [e('option', { value: '', metin: '— Sorumlu yok —' })].concat(kisiler.map(function(x) { return e('option', { value: String(x.id), metin: x.ad, selected: x.id === t.isSorumlu }); }))))]));
        }
        return kap;
    }
    function dpNotlarCiz(ic, v) {
        const n = d.dp.notlar;
        const yer = function(m) { return e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: m }); };
        if (n && n.hata) { ic.appendChild(yer('Notlar okunamadı: ' + n.hata)); return; }
        dpNotFormu(ic, v);
        if (n === null) { ic.appendChild(yer('Okunuyor…')); return; }
        if (!n.notlar.length) { ic.appendChild(yer('Bu dosyada iletişim notu yok.')); return; }
        ic.appendChild(dpTablo('notlar', [
            { ad: 'Tarih', m: function(x) { return x.zaman; }, s: function(x) { return x.sira; } },
            { ad: 'Şekil', m: function(x) { return DP_SEKIL[x.sekil] || x.sekil; } },
            { ad: 'Görüşülen', m: function(x) { return x.gorusulen + (x.telefon ? ' ' + x.telefon : ''); },
              h: function(x) { return e('div', {}, [x.gorusulen, x.telefon ? e('div', { sinif: 'alt', stil: 'white-space:nowrap', metin: x.telefon }) : null]); } },
            { ad: 'Görüşmeyi yapan', m: function(x) { return x.gorusen; } },
            { ad: 'Not', m: function(x) { return x.metin; }, h: function(x) { return e('div', { sinif: 'dp-nf-metin', metin: x.metin }); } },
            { ad: 'Ödeme sözü / iş', m: function(x) { return dpNotIsMetni(x); }, h: function(x) {
                const l = [];
                if (x.odeme) l.push(e('div', {}, [e('b', { metin: 'Söz: ' + dpPara(x.odeme.tutar) + ' · ' + x.odeme.tarih }),
                    x.odeme.durum ? e('div', { sinif: 'alt', metin: (DP_IS_DURUM[x.odeme.durum] || x.odeme.durum) + (x.odeme.sonuc ? ' · ' + (DP_SONUC[x.odeme.sonuc] || x.odeme.sonuc) : '') }) : null]));
                if (x.is) l.push(e('div', {}, [e('span', { metin: 'İş: ' + (x.is.baslik || '') }), x.is.durum ? e('div', { sinif: 'alt', metin: DP_IS_DURUM[x.is.durum] || x.is.durum }) : null]));
                return l.length ? e('div', {}, l) : null;
            } },
            { ad: 'Yazan', m: function(x) { return x.yazan || '—'; }, h: function(x) { return e('div', {}, [x.yazan || '—', e('div', { sinif: 'alt', metin: x.yazildi })]); } }
        ], n.notlar));
    }
    function dpNotIsMetni(x) {
        return [x.odeme ? 'Söz ' + dpPara(x.odeme.tutar) + ' ' + x.odeme.tarih + ' ' + (DP_IS_DURUM[x.odeme.durum] || '') : '', x.is ? 'İş ' + (x.is.baslik || '') + ' ' + (DP_IS_DURUM[x.is.durum] || '') : ''].filter(Boolean).join(' · ');
    }
    // Kayıtlı dosya hesabı ve tahsilat / reddiyat (2. aşama; icra_mali.rs). UYAP'tan yalnız düğmeyle alınır.
    async function dpMaliAl(id) {
        let m;
        try { m = await istek('dosya_mali?dosya=' + id); } catch (x) { m = { hata: x.message }; }
        if (d.dp && d.dp.id === id) { d.dp.mali = m; aktifCiz(); }
    }
    function dpPara(x) { return x == null || x === '' ? '' : Number(x).toLocaleString('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' TL'; }
    // "Hesabı ve tahsilatları UYAP'tan al": önce plan kutusu (istek sayısı), sonra tek dosya işi (`mali: true`).
    function dpMaliDugmesi(k, ana) {
        const dp = d.dp, calisiyor = dosyaIsSuruyor(k.id);
        const kap = e('div', { sinif: 'dp-mali-al' });
        if (!dp.maliPlan) {
            kap.appendChild(e('button', { sinif: 'i-d kucuk' + (ana ? ' ana' : ''), type: 'button', metin: 'Hesabı ve tahsilatları UYAP\'tan al', disabled: calisiyor,
                title: calisiyor ? 'Bu dosyada süren bir işlem var' : 'UYAP\'ın Dosya Hesabı ile Tahsilat ve Reddiyat bilgisini alır ve saklar',
                onclick: function() { dp.maliPlan = true; aktifCiz(); } }));
            return kap;
        }
        kap.classList.add('sg-kutu');
        kap.setAttribute('role', 'group');
        kap.setAttribute('aria-label', 'Hesap ve tahsilat alma planı');
        kap.appendChild(e('div', { stil: 'font-weight:600', metin: 'Bu dosya: UYAP\'a 3 istek' }));
        kap.appendChild(e('div', { sinif: 'dp-not', stil: 'margin-top:2px', metin: 'Dosyayı bulma 1 + dosya hesabı 1 + tahsilat ve reddiyat 1. Sorgu hakkı harcamaz, UYAP\'ta bir şey değişmez. Alınan bilgi saklanır; pencere yeniden açılınca istek atılmaz.' }));
        kap.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Başlat (3 istek)', disabled: calisiyor,
                onclick: async function() { dp.maliPlan = false; await dosyaGuncelle(k.id, { taraf: false, tebligat: false, mali: true }); aktifCiz(); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { dp.maliPlan = false; aktifCiz(); } })]));
        return kap;
    }
    // "Safahatı UYAP'tan al" (01.12.2026): UYAP dosya penceresinin Safahat sekmesi. Önce plan kutusu, sonra tek dosya işi
    // (`safahat: true`; icra_mali::safahat_adim). Kayıtlı safahat dosya_mali ucuyla gelir (dp.mali.safahat).
    function dpSafahatDugmesi(k, ana) {
        const dp = d.dp, calisiyor = dosyaIsSuruyor(k.id);
        const kap = e('div', { sinif: 'dp-mali-al' });
        if (!dp.safahatPlan) {
            kap.appendChild(e('button', { sinif: 'i-d kucuk' + (ana ? ' ana' : ''), type: 'button', metin: 'Safahatı UYAP\'tan al', disabled: calisiyor,
                title: calisiyor ? 'Bu dosyada süren bir işlem var' : 'UYAP\'ın dosya penceresindeki Safahat sekmesini alır ve saklar',
                onclick: function() { dp.safahatPlan = true; aktifCiz(); } }));
            return kap;
        }
        kap.classList.add('sg-kutu');
        kap.setAttribute('role', 'group');
        kap.setAttribute('aria-label', 'Safahat alma planı');
        kap.appendChild(e('div', { stil: 'font-weight:600', metin: 'Bu dosya: UYAP\'a 2 istek' }));
        kap.appendChild(e('div', { sinif: 'dp-not', stil: 'margin-top:2px', metin: 'Dosyayı bulma 1 + safahat 1. Sorgu hakkı harcamaz, UYAP\'ta bir şey değişmez. Alınan safahat saklanır; pencere yeniden açılınca UYAP\'a gitmeden görünür.' }));
        kap.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Başlat (2 istek)', disabled: calisiyor,
                onclick: async function() { dp.safahatPlan = false; await dosyaGuncelle(k.id, { taraf: false, tebligat: false, safahat: true }); aktifCiz(); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { dp.safahatPlan = false; aktifCiz(); } })]));
        return kap;
    }
    // ── Dosya penceresi 4. aşama (30.11.2026): iş listesi ──
    // İşler büro veritabanından (/__cu__/veri/is/…, is_api.rs); UYAP'a istek gitmez. Tek pencere: iş atama, kapatma, aktarma
    // ve onay pencerenin içindeki kutuda yapılır (İş Listesi sayfası öne açılmaz; yalnız "Ayrıntı" onu açar). Burada açılan iş
    // İş Listesi'nin "Tüm işler" sekmesinde de görünür. `konu`: kesinlesme | haciz:<kalem> | odeme_sozu | iletisim (şema 37).
    const DP_KES_ADIM = ['h-odeme-emri', 'h-ptt-teslim', 'h-yolda', 'h-teblig-durum', 'h-mazbata', 'h-mernis', 'h-21-2', 'h-talep-kabul', 'h-itiraz', 'h-kes-tarih', 'h-kes-gonder', 'h-kes-talep', 'h-kesinlesme'];
    const DP_HZ_ADIM = ['h-hz-talep', 'h-hz-tensip', 'h-hz-teb-olustu', 'h-hz-ptt', 'h-hz-teblig'];
    const DP_ACIK_DURUM = ['acik', 'devam', 'onayda'];
    const DP_IS_DURUM = { acik: 'Açık', devam: 'Devam ediyor', onayda: 'Onayda', tamamlandi: 'Tamamlandı', iptal: 'İptal' };
    const DP_SONUC = { olumlu: 'Olumlu', olumsuz: 'Olumsuz', bekliyor: 'Bekliyor' };
    async function dpIslerAl(dp) {
        const s = d.secili;
        if (!s || s.id !== dp.id) return;
        const k = s.veri.kunye;
        try {
            if (!dp.isBen) dp.isBen = await istek('is/ben');
            const q = new URLSearchParams({ gorunum: 'tum', dosya: String(dp.id), dosya_no: k.dosya_no || '', birim_adi: k.birim || '',
                                            durum: 'acik,devam,onayda,tamamlandi,iptal', sinir: '300' });
            const l = await istek('is/liste?' + q.toString());
            if (d.dp !== dp) return;
            dp.isler = l; dp.isHata = '';
        } catch (x) {
            if (d.dp !== dp) return;
            dp.isHata = 'İş Listesi okunamadı: ' + x.message;
            if (!dp.isler) dp.isler = [];
        }
        aktifCiz();
    }
    function dpIslerTazele() { const dp = d.dp; if (!dp) return; dpIslerAl(dp); dpNotlarAl(dp.id); }
    function dpBen() { return (d.dp && d.dp.isBen && d.dp.isBen.ben) || null; }
    function dpSablon(anahtar) { const b = d.dp && d.dp.isBen; return (b && (b.sablonlar || []).find(function(x) { return x.anahtar === anahtar && x.aktif; })) || null; }
    function dpSablonId(id) { const b = d.dp && d.dp.isBen; return (id != null && b && (b.sablonlar || []).find(function(x) { return x.id === id; })) || null; }
    function dpIsAnahtari(t) { const sb = dpSablonId(t.sablon_id); return sb ? sb.anahtar || '' : ''; }
    function dpAcikIsler() { return ((d.dp && d.dp.isler) || []).filter(function(t) { return DP_ACIK_DURUM.indexOf(t.durum) >= 0 && !t.ust_gorev_id; }); }
    function dpKucukHarf(s) { return String(s || '').toLocaleLowerCase('tr-TR').replace(/\s+/g, ' ').trim(); }
    // Borçlunun işi: taraf bağıyla; bağsız (UYAP kartından açılmış) işte taraf adıyla, tek borçlulu dosyada tarafsız iş de.
    function dpBorcluIsi(t, x, tekBorclu) {
        if (t.taraf_id != null) return t.taraf_id === x.bag;
        if (t.taraf_adi) return dpKucukHarf(t.taraf_adi) === dpKucukHarf(x.ad);
        return tekBorclu;
    }
    function dpIsoGun(t) { const p = function(x) { return String(x).padStart(2, '0'); }; return t.getFullYear() + '-' + p(t.getMonth() + 1) + '-' + p(t.getDate()); }
    function dpBugun() { return dpIsoGun(new Date()); }
    // Son gün (geçmişse bugün) + 1 iş günü; cumartesi / pazar atlanır (resmî tatili sunucu bilmez; kullanıcı değiştirebilir).
    function dpErtesi(iso) {
        const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso || '');
        const t = new Date(Math.max(m ? new Date(+m[1], m[2] - 1, +m[3]).getTime() : 0, new Date().setHours(0, 0, 0, 0)));
        t.setDate(t.getDate() + 1);
        while (t.getDay() === 0 || t.getDay() === 6) t.setDate(t.getDate() + 1);
        return dpIsoGun(t);
    }
    // "DD.MM.YYYY …" → "YYYY-MM-DD".
    function dpIsoYap(g) { const m = /(\d{2})[./](\d{2})[./](\d{4})/.exec(g || ''); return m ? m[3] + '-' + m[2] + '-' + m[1] : ''; }
    // Varsayılan sorumlu: dosyadaki son işin sorumlusu, yoksa oturumdaki kişi (haciz kararı 29.11'deki kuralın aynısı).
    function dpVarsayilanSorumlu() {
        const l = ((d.dp && d.dp.isler) || []).filter(function(t) { return t.sorumlu_id; })
            .sort(function(a, b) { return String(b.olusturulma || '').localeCompare(String(a.olusturulma || '')) || b.id - a.id; });
        const ben = dpBen();
        return l.length ? l[0].sorumlu_id : (ben ? ben.id : null);
    }
    function dpCalisabilir(t) {
        const ben = dpBen();
        if (!ben || t.ust_gorev_id || (t.durum !== 'acik' && t.durum !== 'devam')) return false;
        return t.sorumlu_id === ben.id || t.olusturan_id === ben.id || !!ben.yonetici;
    }
    function dpOnaylayabilir(t) {
        const ben = dpBen();
        if (!ben || t.durum !== 'onayda' || t.sorumlu_id === ben.id) return false;
        return !!ben.yonetici || t.olusturan_id === ben.id;
    }
    function dpIsDugmeleri(t) {
        const l = [];
        const dg = function(m, baslik, fn, ana) { l.push(e('button', { sinif: 'i-d kucuk' + (ana ? ' ana' : ''), type: 'button', metin: m, title: baslik, onclick: fn })); };
        if (dpCalisabilir(t)) {
            dg(t.onay_gerekir ? 'Onaya gönder' : 'Tamamla', t.onay_gerekir ? 'İşi yaptım: onaylanmak üzere gönder' : 'İşi tamamla; sonuca göre sıradaki iş önerilir',
               function() { dpPencere({ tur: 'kapat', t: t, sonuc: '', not: '' }); }, true);
            if (t.erteleme_bekliyor) l.push(e('span', { sinif: 'dp-not', stil: 'margin:0', metin: 'aktarım onayda' }));
            else dg('Ertesi güne aktar', 'Son günü ileri al (neden zorunlu; onaylı işte talep onaya gider)', function() { dpPencere({ tur: 'aktar', t: t, gun: dpErtesi(t.son_tarih), not: '' }); });
        }
        if (dpOnaylayabilir(t)) {
            dg('Onayla', 'İşi onayla (isteğe bağlı not)', function() { dpPencere({ tur: 'karar', t: t, kabul: true, not: '' }); }, true);
            dg('Reddet', 'Geri gönder: iş "devam"a döner (gerekçe zorunlu)', function() { dpPencere({ tur: 'karar', t: t, kabul: false, not: '' }); });
        }
        if (window.__cuIsGoster) dg('Ayrıntı', 'İşi İş Listesi\'nde aç: notlar, ekler, geçmiş (bu pencere görev çubuğuna iner)', function() { window.__cuIsGoster(t.id); });
        return l;
    }
    function dpIsSatiri(t) {
        const bilgi = [t.sorumlu_adi || 'Sorumlu yok', 'son gün ' + gunMetni(t.son_tarih) + (t.gecikti ? ' (' + t.gecikme_gun + ' gün gecikti)' : ''),
                       t.durum !== 'acik' ? (DP_IS_DURUM[t.durum] || t.durum) : ''].filter(Boolean).join(' · ');
        // Bağlı belgesi olan iş: adına tıklayınca belge sağdaki pencerede açılır (02.12.2026).
        const dp = d.dp, sk = isBelgeSekmeleri(isBelgeIstekleri(t, dpIsAnahtari(t))), dosya = t.dosya_id || (dp && dp.id);
        const dpTamamla = dpCalisabilir(t) ? function() { dpPencere({ tur: 'kapat', t: t, sonuc: '', not: '' }); } : null;
        const ad = sk && dosya
            ? e('button', { sinif: 'dp-is-ad dp-is-belge', type: 'button', title: 'Bağlı belgeyi aç (sağda açılır; büroda kayıtlı değilse UYAP\'tan getirilir)',
                onclick: function() { belgePencereAc(dosya, sk.sekmeler, sk.aktif, { tamamla: dpTamamla }); } },
                [e('b', { metin: t.baslik }), e('span', { sinif: 'dp-is-belge-i', 'aria-hidden': 'true', metin: 'belge' }), e('span', { sinif: 'dp-is-bilgi', metin: bilgi })])
            : e('div', { sinif: 'dp-is-ad' }, [e('b', { metin: t.baslik }), e('span', { sinif: 'dp-is-bilgi', metin: bilgi })]);
        return e('div', { sinif: 'dp-is' + (t.gecikti ? ' gec' : ''), 'data-is': String(t.id) }, [ad, e('div', { sinif: 'dp-is-d' }, dpIsDugmeleri(t))]);
    }
    // ── Belge penceresi (02.12.2026; evrak_belge.rs) ──
    // Kullanıcı isteği: işe tıklayınca bağlı belge açılsın; talebin tensibi bir düğmeyle UYAP'tan alınıp okunabilsin;
    // dosyanın belgeleri Ne oldu'dan açılabilsin. Belge satır içinde değil, sağda açılan pencerede (tarayıcının PDF
    // görüntüleyicisi; sayfa düzeni bozulmaz, yakınlaştırılabilir) gösterilir; "Büyüt" ile tam ekran.
    // Büroda kayıtlı belge UYAP'a gitmeden açılır. Değilse tek dosya işi `belge` adımıyla getirir: dosyayı bulma 1 + evrak
    // listesi 1 + hazırlık 1 + belge 1; sunucu dosyanın listesini 10 dk akılda tuttuğundan aynı dosyada sonraki belge 1 istek.
    // Durum anahtar başına tutulur: pencere yeniden çizilse de kaldığı yerden devam eder.
    const BELGE = {};
    // Tarih süzgeci yalnız tam yazılmış günle (ya da boşaltılınca) uygulanır (05.12.2026, kullanıcı bulgusu: "01.09.2"
    // yazarken Chrome yılı 0002 sayıp change olayı veriyor, liste anında yeniden çizilince kutu yazılamıyordu).
    function tarihTamMi(v) {
        if (!v) return true;
        const m = /^(\d{4})-\d{2}-\d{2}$/.exec(v);
        return !!m && Number(m[1]) >= 1900 && Number(m[1]) <= 2200;
    }
    const BELGE_KARAR = { kabul: 'Kabul', ret: 'Ret', kismen: 'Kısmen kabul', resen: 'Re\'sen', belirsiz: 'Karar okunamadı' };
    let BP = null;   // açık belge penceresi: { dosya, sekmeler: [{ ad, istek }], aktif, buyuk, sec }
    function belgeAnahtar(dosya, ist) { return [dosya, ist.evrak_no || '', ist.talep_no || '', ist.kalem || '', ist.tensip ? 1 : 0, ist.liste ? 1 : 0, ist.tumu ? 1 : 0, ist.ek || ''].join('|'); }
    // İşin bağlı belgesi ve tensip isteği. UYAP kartından açılan işte bağlı evrak `uyap_karti._evrak`
    // ("evrak no|tür|tarih"); dosya penceresinden açılan haciz işinde konu "haciz:<kalem>[:…]". "Tensip kontrol"
    // şablonlu işte tensip sekmesi önde açılır.
    function isBelgeIstekleri(t, anahtar) {
        const k = t.uyap_karti || {};
        const ev = typeof k._evrak === 'string' ? k._evrak.split('|') : null;
        const no = ev ? parseInt(ev[0], 10) : 0, tur = ev ? (ev[1] || '') : '';
        let belge = null, tensip = null;
        if (no > 0) {
            belge = { evrak_no: no };
            if (/talep/i.test(tur)) tensip = { talep_no: no, tensip: true };
        } else if (/^haciz:/.test(t.konu || '')) {
            const kalem = String(t.konu.split(':')[1] || '').trim();
            if (/^[a-z0-9_]{1,20}$/.test(kalem)) { belge = { kalem: kalem }; tensip = { kalem: kalem, tensip: true }; }
        }
        return { belge: belge, tensip: tensip, adi: tur || '', tensipOnde: !!(tensip && anahtar === 'h-hz-tensip') };
    }
    function isBelgeSekmeleri(b) {
        if (!b.belge) return null;
        const l = [{ ad: b.tensip ? 'Talep' : 'Belge', istek: b.belge }];
        if (b.tensip) l.push({ ad: 'Tensip', istek: b.tensip });
        return { sekmeler: l, aktif: b.tensipOnde ? 1 : 0 };
    }
    function belgeSorgu(dosya, ist) {
        const q = new URLSearchParams({ dosya: String(dosya) });
        if (ist.evrak_no) q.set('evrak', String(ist.evrak_no));
        if (ist.talep_no) q.set('talep', String(ist.talep_no));
        if (ist.kalem) q.set('kalem', ist.kalem);
        if (ist.tensip) q.set('tensip', '1');
        if (ist.ek) q.set('ek', String(ist.ek));
        return 'is_belgesi?' + q.toString();
    }
    function belgeDurumu(dosya, ist) {
        const k = belgeAnahtar(dosya, ist);
        if (!BELGE[k]) BELGE[k] = { dosya: dosya, istek: ist, asama: 'yeni' };
        return k;
    }
    // Değişen durum: pencere o belgeyi gösteriyorsa yeniden çizilir; durum satırları ([data-belge]) da.
    function belgeCiz(k) {
        if (BP && belgeAnahtar(BP.dosya, BP.sekmeler[BP.aktif].istek) === k) bpCiz();
        document.querySelectorAll('[data-belge="' + k + '"]').forEach(function(el) { if (el._ciz) el._ciz(); });
    }
    async function belgeYukle(k) {
        const s = BELGE[k];
        s.asama = 'yukle'; belgeCiz(k);
        try {
            const z = await istek(belgeSorgu(s.dosya, s.istek));
            if (z.hedef === 'evrak' && z.belge && z.belge.var) { s.belge = z.belge; s.asama = 'goster'; belgeCiz(k); return; }
            await belgeIsBaslat(k);
        } catch (x) { s.asama = 'hata'; s.mesaj = x.message; belgeCiz(k); }
    }
    async function belgeIsBaslat(k) {
        const s = BELGE[k];
        if (dosyaIsSuruyor(s.dosya)) { s.asama = 'hata'; s.mesaj = 'Bu dosyada süren bir UYAP işi var; bitince yeniden deneyin.'; belgeCiz(k); return; }
        s.asama = 'is'; s.mesaj = s.istek.tumu ? 'Belgeler UYAP\'tan indiriliyor…' : s.istek.liste ? 'Evrak listesi UYAP\'tan alınıyor…' : 'UYAP\'tan alınıyor…'; s.captcha = null; belgeCiz(k);
        try {
            const t = await gtIstek('/dosya', { dosya: s.dosya, taraf: false, tebligat: false, belge: s.istek });
            if (!t || !t.id) throw new Error('İş başlatılamadı.');
            s.isId = t.id;
            belgeYokla(k);
        } catch (x) { s.asama = 'hata'; s.mesaj = x.message; belgeCiz(k); }
    }
    async function belgeYokla(k) {
        const s = BELGE[k];
        if (!s || s.asama !== 'is') return;
        let t;
        try { t = await gtIstek('/dosya/' + s.isId); } catch (x) { setTimeout(function() { belgeYokla(k); }, 4000); return; }
        if (GT_SON.indexOf(t.durum) < 0) {
            const yeniCaptcha = t.captcha && (!s.captcha || s.captcha.n !== t.captcha.n);
            s.captcha = t.captcha || null;
            if (yeniCaptcha || (!t.captcha && s.mesaj !== (t.mesaj || ''))) { s.mesaj = t.mesaj || s.mesaj; belgeCiz(k); }
            setTimeout(function() { belgeYokla(k); }, 1500);
            return;
        }
        s.captcha = null;
        const r = t.belge_sonuc;
        try {
            if (!r) {
                s.asama = 'hata';
                s.mesaj = t.durum === 'bitti' ? 'Bu dosyada o sırada başka bir UYAP işi sürüyordu; bitti. Yeniden deneyin.' : (t.mesaj || 'İş tamamlanamadı.');
            } else if (r.durum === 'var' && r.no) {
                s.belge = await istek('evrak_belge?dosya=' + s.dosya + '&no=' + r.no + (r.ek ? '&ek=' + r.ek : ''));
                s.asama = 'goster';
            } else { s.asama = r.durum === 'hata' ? 'hata' : 'mesaj'; s.mesaj = r.mesaj || t.mesaj || ''; s.sonuc = r.durum; }
        } catch (x) { s.asama = 'hata'; s.mesaj = x.message; }
        belgeCiz(k);
        // Dosya penceresi açıksa: haciz adımları ve belge listesi yeni evrak listesiyle yenilenir (UYAP'a gitmez).
        if (d.secili && d.secili.id === s.dosya) {
            try { d.secili.haciz = await istek('haciz_dosya?dosya=' + s.dosya); } catch (x) {}
            if (d.dp && d.dp.id === s.dosya) dpEvraklarAl(s.dosya);
        }
    }
    // Belge penceresini açar. sekmeler: [{ ad, istek }]; sec: { tamamla (kabul kararında "İşi tamamla") }.
    function belgePencereAc(dosya, sekmeler, aktif, sec) {
        stilKur();   // İcra sayfası hiç açılmamış olabilir: pencerenin stilleri ondadır.
        BP = { dosya: dosya, sekmeler: sekmeler, aktif: aktif || 0, buyuk: !!(BP && BP.buyuk), sec: sec || {} };
        bpCiz();
        bpSekmeYukle();
        const p = document.getElementById('cu-belge-pencere');
        const ilk = p && p.querySelector('.bp-kapat');
        if (ilk) ilk.focus({ preventScroll: true });
    }
    function bpSekmeYukle() {
        const k = belgeDurumu(BP.dosya, BP.sekmeler[BP.aktif].istek);
        if (BELGE[k].asama === 'yeni') belgeYukle(k);
    }
    function bpKapat() {
        const p = document.getElementById('cu-belge-pencere');
        if (p) p.remove();
        BP = null;
        document.removeEventListener('keydown', bpTus, true);
    }
    function bpTus(ev) {
        if (ev.key !== 'Escape' || !BP) return;
        const p = document.getElementById('cu-belge-pencere');
        // Pencerenin içindeyken (ya da odak hiçbir yerde değilken) Esc pencereyi kapatır; dosya penceresine geçmez.
        if (p && (p.contains(document.activeElement) || document.activeElement === document.body)) { ev.stopPropagation(); ev.preventDefault(); bpKapat(); }
    }
    function bpDugme(m, baslik, fn, sinif) { return e('button', { sinif: 'bp-d' + (sinif ? ' ' + sinif : ''), type: 'button', metin: m, title: baslik || '', onclick: fn }); }
    function bpCiz() {
        if (!BP) return;
        let p = document.getElementById('cu-belge-pencere');
        const yeni = !p;
        if (yeni) {
            p = e('div', { id: 'cu-belge-pencere', role: 'dialog', 'aria-label': 'Belge penceresi' });
            document.body.appendChild(p);
            document.addEventListener('keydown', bpTus, true);
        }
        p.classList.toggle('buyuk', BP.buyuk);
        const sk = BP.sekmeler[BP.aktif];
        const k = belgeDurumu(BP.dosya, sk.istek), s = BELGE[k];
        // PDF yeniden yüklenmesin: aynı belge gösteriliyorsa yalnız üst kısım yenilenir.
        const govdeAnahtar = k + '#' + s.asama + '#' + (s.belge ? s.belge.no : '');
        const eskiGovde = p.querySelector('.bp-govde');
        const govdeKalsin = eskiGovde && eskiGovde.getAttribute('data-anahtar') === govdeAnahtar && !s.captcha;
        const ust = e('div', { sinif: 'bp-ust' });
        const bas = e('div', { sinif: 'bp-bas' });
        if (BP.sekmeler.length > 1) {
            bas.appendChild(e('div', { sinif: 'bp-sekmeler', role: 'tablist' }, BP.sekmeler.map(function(x, i) {
                return e('button', { sinif: 'bp-sekme' + (i === BP.aktif ? ' on' : ''), type: 'button', role: 'tab', 'aria-selected': i === BP.aktif ? 'true' : 'false', metin: x.ad,
                    title: x.istek.tensip ? 'Talebin tensip zaptı: büroda yoksa UYAP\'ta bakılır (evrak listesi; tensip geldiyse indirilir)' : '',
                    onclick: function() { if (BP.aktif !== i) { BP.aktif = i; bpCiz(); bpSekmeYukle(); } } });
            })));
        } else bas.appendChild(e('b', { sinif: 'bp-ad', metin: sk.ad }));
        bas.appendChild(e('span', { sinif: 'bp-bosluk' }));
        bas.appendChild(bpDugme(BP.buyuk ? 'Küçült' : 'Büyüt', BP.buyuk ? 'Sağ yarıya döndür' : 'Tam ekran', function() { BP.buyuk = !BP.buyuk; bpCiz(); }));
        bas.appendChild(bpDugme('Kapat', 'Pencereyi kapat (Esc)', bpKapat, 'bp-kapat'));
        ust.appendChild(bas);
        const b = s.belge || {}, ev = b.evrak || {};
        if (s.asama === 'goster') {
            ust.appendChild(e('div', { sinif: 'bp-bilgi', metin: (b.ek ? [b.tur || 'Ek', 'evrak ' + b.no + ' (' + (ev.tur || 'evrak') + ') eki ' + b.ek, ev.tarih]
                : [ev.tur || b.tur || 'Evrak', 'evrak ' + b.no, ev.tarih]).filter(Boolean).join(' · ') +
                (b.alim ? ' — UYAP\'tan alındı ' + b.alim : '') }));
            const ok = b.okunan;
            if (ok && ok.tur === 'tensip') {
                const kl = ok.kararlar || [];
                const satir = e('div', { sinif: 'bp-karar k-' + (ok.karar || 'belirsiz') }, [e('span', { metin: 'Karar: ' }), e('b', { metin: BELGE_KARAR[ok.karar] || ok.karar || 'Karar okunamadı' })]);
                if (ok.karar === 'kabul' && BP.sec.tamamla) satir.appendChild(bpDugme('İşi tamamla', 'Talep kabul edildi: işi tamamla (onaylı işte onaya gönderir)', function() { BP.sec.tamamla(); }, 'ana'));
                ust.appendChild(satir);
                if (kl.length > 1 || kl.some(function(x) { return x.gerekce; })) {
                    ust.appendChild(e('ul', { sinif: 'bp-kalemler' }, kl.map(function(x) {
                        return e('li', {}, [e('b', { metin: (BELGE_KARAR[x.karar] || x.karar) + ': ' }), e('span', { metin: x.kalem || '' }),
                            x.gerekce ? e('span', { sinif: 'bp-soluk', metin: ' — ' + x.gerekce }) : null]);
                    })));
                }
            }
        }
        const eskiUst = p.querySelector('.bp-ust');
        if (eskiUst) eskiUst.replaceWith(ust); else p.appendChild(ust);
        if (govdeKalsin) return;
        const govde = e('div', { sinif: 'bp-govde', 'data-anahtar': govdeAnahtar });
        const not = function(metin, hata) { return e('div', { sinif: 'bp-not' + (hata ? ' hata' : ''), role: 'status', metin: metin }); };
        if (s.asama === 'yeni' || s.asama === 'yukle') govde.appendChild(not('Büro veritabanına bakılıyor…'));
        else if (s.asama === 'is') {
            govde.appendChild(not(s.mesaj || 'UYAP\'tan alınıyor…'));
            if (s.captcha && typeof gtCaptchaCiz === 'function') { const ck = e('div', { sinif: 'bp-not' }); govde.appendChild(ck); gtCaptchaCiz(ck, { id: s.isId, captcha: s.captcha }, '/dosya', function() { belgeYokla(k); }); }
        } else if (s.asama === 'mesaj' || s.asama === 'hata') {
            govde.appendChild(not(s.mesaj || '', s.asama === 'hata'));
            const tensip = !!sk.istek.tensip;
            govde.appendChild(e('div', { sinif: 'bp-not' }, [bpDugme(tensip && s.sonuc === 'tensip_yok' ? 'Yeniden kontrol et' : 'Yeniden dene',
                tensip ? 'Evrak listesini UYAP\'tan yeniden okur (yaklaşık 2 istek; tensip geldiyse +1–2).' : 'UYAP\'tan yeniden dener (en çok 4 istek).', function() { belgeIsBaslat(k); })]));
        } else if (s.asama === 'goster') bpBelgeGovdesi(govde, s, k);
        if (eskiGovde) eskiGovde.replaceWith(govde); else p.appendChild(govde);
    }
    // Belgenin kendisi: PDF (yerelde hazırlanır, UYAP'a gitmez) ya da çevrilemiyorsa okunan metin.
    async function bpBelgeGovdesi(govde, s, k) {
        if (!s.pdf) {
            govde.appendChild(e('div', { sinif: 'bp-not', metin: 'Belge hazırlanıyor…' }));
            // İkili uç (05.12.2026): PDF base64/JSON olmadan gelir, tarayıcı önbelleğe alır (v = alım zamanı; belge
            // yenilenince adres değişir). Blob tarayıcının tuttuğu ikili veridir (JS dizgisi değil); tek aktarım.
            const adres = UC + 'evrak_pdf?dosya=' + encodeURIComponent(s.dosya) + '&no=' + encodeURIComponent(s.belge.no) +
                          (s.belge.ek ? '&ek=' + encodeURIComponent(s.belge.ek) : '') + '&v=' + encodeURIComponent(s.belge.alim || '');
            try {
                const r = await fetch(adres, { credentials: 'same-origin' });
                if (r.ok) s.pdf = { url: URL.createObjectURL(await r.blob()) };
                else {
                    let neden = 'HTTP ' + r.status;
                    try { const j = await r.json(); neden = j.neden || j.error || neden; } catch (x) {}
                    s.pdf = { neden: neden };
                }
            } catch (x) { s.pdf = { neden: x.message }; }
            if (!govde.isConnected) return;
            govde.textContent = '';
        }
        // Telefon tarayıcıları (Android Chrome: navigator.pdfViewerEnabled === false) sayfa içinde PDF göstermez; çerçevede
        // dosya adıyla "Aç" kutusu çıkar ve blob adresini açamaz (05.12.2026, kullanıcı: "mobilde … belgeyi açamıyorum").
        // Orada belge PDF.js ile sayfa sayfa çizilir (06.12.2026, kullanıcı onayı; uyap_core/yazi/pdfjs-*, yerelden sunulur,
        // dışarıya istek yok); üstte "İndir" düğmesi. PDF.js açılamazsa okunan metin gösterilir.
        if (s.pdf.url && navigator.pdfViewerEnabled === false) {
            const ad = ((s.belge.tur || 'Belge') + ' evrak ' + s.belge.no + (s.belge.ek ? ' ek ' + s.belge.ek : '')).replace(/[\\/:*?"<>|]+/g, '-').trim() + '.pdf';
            govde.appendChild(e('div', { sinif: 'bp-not', stil: 'display:flex;align-items:center;gap:8px;flex-wrap:wrap;padding:6px 16px' }, [
                e('a', { sinif: 'i-d kucuk', href: s.pdf.url, download: ad, 'data-uyap-internal': '1', stil: 'text-decoration:none', metin: 'İndir (telefonun PDF uygulamasında aç)' })]));
            const sayfalar = e('div', { sinif: 'bp-pdfjs', role: 'document', 'aria-label': (s.belge.tur || 'Belge') + ' · evrak ' + s.belge.no,
                stil: 'flex:1;min-height:0;overflow:auto;padding:8px;-webkit-overflow-scrolling:touch' }, [e('div', { sinif: 'bp-not', role: 'status', metin: 'Belge açılıyor…' })]);
            govde.appendChild(sayfalar);
            bpPdfCiz(sayfalar, s.pdf.url).catch(function(x) {
                if (!sayfalar.isConnected) return;
                sayfalar.textContent = '';
                sayfalar.appendChild(e('div', { sinif: 'bp-not' + (s.belge.metin ? '' : ' hata'), metin: 'Belge burada çizilemedi (' + (x && x.message || x) + '). Yukarıdaki "İndir" ile açabilirsiniz.' + (s.belge.metin ? ' Okunan metni:' : '') }));
                if (s.belge.metin) sayfalar.appendChild(e('div', { sinif: 'bp-metin', tabindex: '0', metin: s.belge.metin }));
            });
        } else if (s.pdf.url) govde.appendChild(e('iframe', { src: s.pdf.url + '#view=FitH', title: (s.belge.tur || 'Belge') + ' · evrak ' + s.belge.no }));
        else if (s.belge.metin) {
            govde.appendChild(e('div', { sinif: 'bp-not', metin: 'Belge PDF olarak gösterilemedi (' + s.pdf.neden + '); okunan metni:' }));
            govde.appendChild(e('div', { sinif: 'bp-metin', tabindex: '0', metin: s.belge.metin }));
        } else govde.appendChild(e('div', { sinif: 'bp-not hata', metin: 'Belge gösterilemedi: ' + s.pdf.neden }));
    }
    // PDF.js (Mozilla, Apache-2.0; uyap_core/yazi/pdfjs-6.5.438, KAYNAK.txt): ilk kullanımda bir kez yüklenir.
    const PDFJS_KOK = '/__cu__/yazi/pdfjs-6.5.438/';
    let pdfjsYukleme = null;
    function pdfjsAl() {
        if (!pdfjsYukleme) {
            pdfjsYukleme = import(PDFJS_KOK + 'pdf.min.js').then(function(m) {
                m.GlobalWorkerOptions.workerSrc = PDFJS_KOK + 'pdf.worker.min.js';
                return m;
            }).catch(function(x) { pdfjsYukleme = null; throw x; });
        }
        return pdfjsYukleme;
    }
    // Sayfalar kabın genişliğine sığdırılır (yüksek çözünürlüklü ekranda keskin, en çok 2×); sırayla çizilir.
    async function bpPdfCiz(kap, url) {
        const pdfjs = await pdfjsAl();
        const belge = await pdfjs.getDocument({ url: url, wasmUrl: PDFJS_KOK + 'wasm/', enableScripting: false }).promise;
        if (!kap.isConnected) { belge.destroy(); return; }
        kap.textContent = '';
        const genislik = Math.max(200, (kap.clientWidth || window.innerWidth) - 16);
        const oran = Math.min(window.devicePixelRatio || 1, 2);
        try {
            for (let n = 1; n <= belge.numPages; n++) {
                if (!kap.isConnected) break;
                const sayfa = await belge.getPage(n);
                const olcek = genislik / sayfa.getViewport({ scale: 1 }).width;
                const v = sayfa.getViewport({ scale: olcek * oran });
                const c = document.createElement('canvas');
                c.width = Math.floor(v.width); c.height = Math.floor(v.height);
                c.style.cssText = 'display:block;margin:0 auto 8px;background:#fff;box-shadow:0 1px 3px rgba(0,0,0,.2);width:' + Math.floor(v.width / oran) + 'px;height:' + Math.floor(v.height / oran) + 'px';
                c.setAttribute('role', 'img');
                c.setAttribute('aria-label', 'Sayfa ' + n + ' / ' + belge.numPages);
                kap.appendChild(c);
                await sayfa.render({ canvas: c, viewport: v }).promise;
                sayfa.cleanup();
            }
        } finally { belge.destroy(); }
    }
    // İş Listesi'nin iş paneli için (isler.js): işe bağlı belgenin satırı ("Belgeyi aç"); `ac` ise pencere hemen açılır.
    window.__cuIsBelgesi = function(t, anahtar, sec) {
        if (!t || !t.dosya_id) return null;
        const b = isBelgeIstekleri(t, anahtar), sk = isBelgeSekmeleri(b);
        if (!sk) return null;
        stilKur();
        sec = sec || {};
        const ac = function() { belgePencereAc(t.dosya_id, sk.sekmeler, sk.aktif, { tamamla: sec.tamamla }); };
        const kap = e('div', { sinif: 'cu-belge-satir' }, [
            e('span', { metin: 'Bağlı belge' + (b.adi ? ': ' + b.adi : b.belge.kalem ? ': ' + (DP_KALEM_ADI[b.belge.kalem] || b.belge.kalem) + ' haczi talebi' : '') + (b.tensip ? ' (tensibiyle)' : '') }),
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Belgeyi aç', title: 'Sağda açılır. Büroda kayıtlı değilse UYAP\'tan getirilir (en çok 4 istek).', onclick: ac })]);
        if (sec.ac) setTimeout(ac, 0);
        return kap;
    };
    // ── Ne oldu → Belgeler: dosyanın kayıtlı evrak listesi (UYAP'a gitmez); satıra tıklayınca belge penceresi.
    // Kendiliğinden tazeleme (05.12.2026, kullanıcı isteği: "sayfa güncellenirken yeni belgeler gelmiyor"): kayıtlı liste
    // hemen gösterilir; liste DP_LISTE_TAZE_DK dakikadan eskiyse ya da hiç alınmadıysa arka planda UYAP'tan tazelenir
    // (dosyayı bulma 1 + liste 1 istek, belge indirilmez) ve iş bitince liste kendiliğinden yeniden çizilir (belgeYokla).
    // Aynı dosya bir sayfa ömründe en fazla bir kez kendiliğinden tazelenir: UYAP hata verirse döngüye girmez.
    const DP_LISTE_TAZE_DK = 30;
    const dpKendiligindenTazelenen = new Set();
    async function dpEvraklarAl(id) {
        let v;
        try { v = await istek('evrak_listesi?dosya=' + id); } catch (x) { v = { hata: x.message, evraklar: [] }; }
        if (d.dp && d.dp.id === id) { d.dp.evraklar = v; aktifCiz(); }
        const eski = !v.hata && (v.yas_dk === null || v.yas_dk === undefined || v.yas_dk >= DP_LISTE_TAZE_DK);
        if (eski && !dpKendiligindenTazelenen.has(id) && !dosyaIsSuruyor(id) && d.dp && d.dp.id === id) {
            dpKendiligindenTazelenen.add(id);
            const lk = belgeDurumu(id, { liste: true });
            if (BELGE[lk].asama !== 'is') belgeIsBaslat(lk);
        }
    }
    function dpBelgelerBolumu(ic, k) {
        const v = d.dp.evraklar;
        if (!v) { ic.appendChild(e('div', { sinif: 'dp-not', metin: 'Okunuyor…' })); return; }
        const lk = belgeDurumu(k.id, { liste: true }), ls = BELGE[lk];
        const durum = e('div', { sinif: 'dp-mali-not', 'data-belge': lk });
        durum._ciz = function() {
            durum.textContent = '';
            const calisiyor = ls.asama === 'is' || dosyaIsSuruyor(k.id);
            durum.appendChild(e('span', { sinif: 'dp-not', stil: 'margin:0', metin: ls.asama === 'is' ? (ls.mesaj || 'Evrak listesi UYAP\'tan alınıyor…')
                : ls.asama === 'hata' ? ls.mesaj : (v.alim ? 'Liste UYAP\'tan alındı: ' + v.alim + '. ' : 'Liste UYAP\'tan henüz alınmadı. ') +
                  'Büroda kayıtlı belge hemen açılır; öteki belge ilk açılışta UYAP\'tan alınır.' }));
            durum.appendChild(e('button', { sinif: 'i-d kucuk' + (v.alim ? '' : ' ana'), type: 'button', metin: 'Evrak listesini UYAP\'tan al', disabled: calisiyor,
                title: calisiyor ? 'Süren bir UYAP işi var' : 'Dosyayı bulma 1 + evrak listesi 1 istek. Belge indirilmez.', onclick: function() { belgeIsBaslat(lk); } }));
        };
        durum._ciz();
        ic.appendChild(durum);
        // Bütün belgeleri bu bilgisayara indir (05.12.2026, kullanıcı isteği): büroda kayıtlı olmayan asıl evraklar sırayla
        // indirilip kaydedilir (evrak_belge.rs tumunu_indir); sonra her belge UYAP'a gitmeden açılır.
        const tk = belgeDurumu(k.id, { tumu: true }), ts = BELGE[tk];
        const tum = e('div', { sinif: 'dp-mali-not', 'data-belge': tk });
        tum._ciz = function() {
            tum.textContent = '';
            const l0 = dpBelgeSatirlari(v.evraklar || []), eksik = l0.filter(function(x) { return !x.kayitli; }).length;
            const calisiyor = ts.asama === 'is' || ls.asama === 'is' || dosyaIsSuruyor(k.id);
            const yazi = ts.asama === 'is' ? (ts.mesaj || 'Belgeler UYAP\'tan indiriliyor…')
                : (ts.asama === 'hata' || ts.asama === 'mesaj') && ts.mesaj ? ts.mesaj
                : l0.length ? (l0.length - eksik) + ' / ' + l0.length + ' belge bu bilgisayarda kayıtlı.' : '';
            if (yazi) tum.appendChild(e('span', { sinif: 'dp-not', stil: 'margin:0', metin: yazi }));
            tum.appendChild(e('button', { sinif: 'i-d kucuk' + (eksik ? ' ana' : ''), type: 'button', metin: eksik ? 'Kalan ' + eksik + ' belgeyi indir' : 'Tüm belgeleri indir', disabled: calisiyor,
                title: calisiyor ? 'Süren bir UYAP işi var' : 'Evrak listesi yeniden alınır; büroda kayıtlı olmayan her belge ve ek UYAP\'tan indirilip bu bilgisayara kaydedilir (belge başına 1 istek).',
                onclick: function() { belgeIsBaslat(tk); } }));
        };
        tum._ciz();
        ic.appendChild(tum);
        if (v.hata) { ic.appendChild(e('div', { sinif: 'dp-nf-hata', metin: 'Kayıtlı liste okunamadı: ' + v.hata })); return; }
        const l = dpBelgeSatirlari(v.evraklar || []);
        if (!l.length) { ic.appendChild(e('div', { sinif: 'dp-not', metin: 'Kayıtlı evrak yok.' })); return; }
        // Başka dosyanın evrakı (dava: görevsizlikle gelen önceki dosya, tevzi dosyası; 15.12.2026) ayrı başlık altında.
        // İcra dosyasında `diger_dosya` hep boş: tek tablo, eskisi gibi.
        const kendi = l.filter(function(x) { return !x.diger_dosya; }), digerler = [];
        l.forEach(function(x) { if (x.diger_dosya && digerler.indexOf(x.diger_dosya) < 0) digerler.push(x.diger_dosya); });
        if (kendi.length) dpBelgeTablosu(ic, k, 'belgeler', kendi);
        else if (digerler.length) ic.appendChild(e('div', { sinif: 'dp-not', metin: 'Bu dosyanın kendi evrakı listede yok.' }));
        digerler.forEach(function(g, i) {
            const gl = l.filter(function(x) { return x.diger_dosya === g; });
            ic.appendChild(e('h4', { metin: (/tevzi/i.test(g) ? 'Tevzi dosyası: ' : 'Önceki dosya: ') + g + ' (' + gl.filter(function(x) { return !x.ekSira; }).length + ' evrak)' }));
            dpBelgeTablosu(ic, k, 'belgeler-g' + i, gl);
        });
    }
    function dpBelgeTablosu(ic, k, anahtar, l) {
        ic.appendChild(dpTablo(anahtar, [
            { ad: 'Tarih', m: function(x) { return x.tarih || ''; }, s: function(x) { return x.sira || ''; } },
            { ad: 'Tür', m: function(x) { return x.tur || ''; } },
            { ad: 'Açıklama', m: function(x) { return x.aciklama || ''; } },
            { ad: 'Gönderen', m: function(x) { return x.gonderen || ''; } },
            { ad: 'Ek', m: function(x) { return x.ekSira ? '' : x.ek ? String(x.ek) : ''; }, s: function(x) { return x.ekSira ? 0 : x.ek || 0; } },
            { ad: 'Büroda', m: function(x) { return x.kayitli ? 'Kayıtlı' : ''; } }], l,
            { tikla: function(x) {
                const ist = x.ekSira ? { evrak_no: x.no, ek: x.ekSira } : { evrak_no: x.no };
                belgePencereAc(k.id, [{ ad: x.ekSira ? (x.ekAd || 'Ek') : (x.tur || 'Belge'), istek: ist }], 0, {});
              },
              ipucu: 'Belgeyi aç (büroda kayıtlı değilse UYAP\'tan alınır)' }));
    }
    // Belge listesinin satırları: her asıl evrakın altında ekleri (05.12.2026, kullanıcı bulgusu: avukatın talebi -ör. takibin
    // kesinleştirilmesi talebi- UYAP'ta tensip zaptının eki olarak gelir ve listede hiç görünmüyordu). Ek satırı asıl evrakın
    // tarih ve sırasını taşır: tarihe göre sıralamada evrakının hemen altında kalır.
    function dpBelgeSatirlari(evraklar) {
        const l = [];
        evraklar.forEach(function(x) {
            l.push(x);
            (x.ekler || []).forEach(function(ek) {
                l.push({ no: x.no, ekSira: ek.sira, ekAd: ek.ad || '', tarih: x.tarih, sira: x.sira, gonderen: x.gonderen, diger_dosya: x.diger_dosya,
                    tur: '↳ Ek ' + ek.sira + ': ' + (ek.ad || '(adsız)'), aciklama: (x.tur || 'Evrak') + ' ' + x.no + ' eki', kayitli: !!ek.kayitli });
            });
        });
        return l;
    }
    // "İş ata" kutusu. on: { anahtar (şablon), baslik, konu, taraf_id, taraf_adi, son_tarih, aciklama }.
    function dpIsAta(on) {
        const dp = d.dp;
        if (!dp || !dp.isBen) { bildir('İş Listesi okunuyor; biraz sonra yeniden deneyin.'); return; }
        on = Object.assign({ sablon_id: null, baslik: '', konu: '', taraf_id: null, taraf_adi: '', son_tarih: '', sorumlu_id: dpVarsayilanSorumlu(), aciklama: '', etiketler: [] }, on || {});
        if (on.anahtar) {
            const sb = dpSablon(on.anahtar);
            if (sb) { on.sablon_id = sb.id; if (!on.baslik) on.baslik = (on.taraf_adi ? on.taraf_adi + ' – ' : '') + sb.baslik + (on.ek ? ' (' + on.ek + ')' : ''); }
            else if (!on.baslik) on.baslik = on.yedek || '';
        }
        dpPencere({ tur: 'ata', on: on });
    }
    function dpPencere(p) { if (!d.dp) return; p.hata = ''; p.calisiyor = false; d.dp.isPencere = p; aktifCiz(); }
    function dpPencereCiz(kok) {
        const dp = d.dp, p = dp && dp.isPencere;
        if (!p) return;
        const s = d.secili, v = s.veri;
        const kapat = function() { dp.isPencere = null; aktifCiz(); };
        const kod = 'dp-pk-' + p.tur;
        const alan = function(ad, etiket, girdi) { girdi.id = kod + '-' + ad; return e('label', { sinif: 'dp-nf-alan', for: girdi.id }, [e('span', { metin: etiket }), girdi]); };
        const hata = e('div', { sinif: 'dp-nf-hata', role: 'alert', metin: p.hata || '' });
        const hataYaz = function(m) { p.hata = m; hata.textContent = m; };
        const dugme = function(m, fn, ana) { return e('button', { sinif: 'i-d kucuk' + (ana ? ' ana' : ''), type: 'button', metin: m, disabled: p.calisiyor && ana, onclick: fn }); };
        const calis = async function(fn) {
            if (p.calisiyor) return;
            p.calisiyor = true; hataYaz('');
            try { await fn(); } catch (x) { p.calisiyor = false; if (dp.isPencere === p) { p.hata = x.message; aktifCiz(); } return; }
            p.calisiyor = false;
        };
        const kisiSec = function(secili, yaz) {
            return e('select', { onchange: function(ev) { yaz(Number(ev.target.value) || null); } }, [e('option', { value: '', metin: '— Sorumlu yok —' })].concat(
                ((dp.isBen && dp.isBen.kisiler) || []).map(function(x) { return e('option', { value: String(x.id), metin: x.ad || x.hesap, selected: x.id === secili }); })));
        };
        const ic = [];
        const t = p.t;
        let baslik = '';
        if (t) ic.push(e('div', { sinif: 'dp-pk-is' }, [e('b', { metin: t.baslik }), e('div', { sinif: 'dp-not', stil: 'margin-top:2px', metin: 'Sorumlu: ' + (t.sorumlu_adi || 'yok') + ' · son gün ' + gunMetni(t.son_tarih) })]));
        if (p.tur === 'ata') {
            baslik = 'İş ata';
            const on = p.on;
            const sablonlar = ((dp.isBen && dp.isBen.sablonlar) || []).filter(function(x) { return x.aktif; }).slice().sort(function(a, b) { return a.baslik.localeCompare(b.baslik, 'tr'); });
            const sb = dpSablonId(on.sablon_id);
            const basGirdi = e('input', { type: 'text', value: on.baslik, maxlength: 300, required: true, oninput: function(ev) { on.baslik = ev.target.value; } });
            const sablonSec = e('select', { onchange: function(ev) {
                const eski = dpSablonId(on.sablon_id), yeni = dpSablonId(Number(ev.target.value) || null);
                const onEk = on.taraf_adi ? on.taraf_adi + ' – ' : '';
                if (!on.baslik.trim() || (eski && on.baslik === onEk + eski.baslik)) on.baslik = yeni ? onEk + yeni.baslik : '';
                on.sablon_id = yeni ? yeni.id : null;
                aktifCiz();
            } }, [e('option', { value: '', metin: '— Şablonsuz —' })].concat(sablonlar.map(function(x) { return e('option', { value: String(x.id), metin: x.baslik, selected: x.id === on.sablon_id }); })));
            const borclular = v.taraflar.filter(function(x) { return x.rol === 'borclu'; });
            const tarafSec = e('select', { onchange: function(ev) {
                const b = borclular.find(function(x) { return String(x.bag) === ev.target.value; });
                on.taraf_id = b ? b.bag : null; on.taraf_adi = b ? b.ad : '';
            } }, [e('option', { value: '', metin: 'Dosya geneli' })].concat(borclular.map(function(x) { return e('option', { value: String(x.bag), metin: x.ad, selected: x.bag === on.taraf_id }); })));
            const gun = e('input', { type: 'date', value: on.son_tarih, oninput: function(ev) { on.son_tarih = ev.target.value; } });
            const etiketler = ((dp.isBen && dp.isBen.etiketler) || []).filter(function(x) { return /^is-/.test(x.anahtar || '') || x.anahtar === 'e-haciz' || x.anahtar === 'e-tahsilat' || x.anahtar === 'e-muvekkil'; });
            const sbEt = (sb && sb.etiketler) || [];
            const aciklama = e('textarea', { rows: 2, maxlength: 4000, placeholder: 'Ne yapılacak? (isteğe bağlı)', oninput: function(ev) { on.aciklama = ev.target.value; } });
            aciklama.value = on.aciklama || '';
            ic.push(e('div', { sinif: 'dp-pk-izgara' }, [
                alan('sablon', 'Şablon', sablonSec), alan('baslik', 'Başlık', basGirdi),
                alan('taraf', 'Borçlu', tarafSec), alan('gun', 'Son gün', gun),
                alan('sorumlu', 'Sorumlu', kisiSec(on.sorumlu_id, function(x) { on.sorumlu_id = x; }))]));
            ic.push(e('div', { sinif: 'dp-not', metin: sb ? 'Şablon: ' + (sb.kontrol || sb.aciklama || sb.baslik) + (on.son_tarih ? '' : ' · Son gün boş kalırsa şablon süresi: ' + (sb.sure_metni || '')) : 'Şablonsuz işte son gün seçilmeli.' }));
            if (etiketler.length) ic.push(e('div', { sinif: 'dp-pk-etiket', role: 'group', 'aria-label': 'Etiketler' }, [e('span', { sinif: 'dp-not', stil: 'margin:0', metin: 'Etiket:' })].concat(etiketler.map(function(x) {
                const sabit = sbEt.indexOf(x.id) >= 0, secili = sabit || on.etiketler.indexOf(x.id) >= 0;
                return e('button', { sinif: 'dp-cip' + (secili ? ' sec' : ''), type: 'button', 'aria-pressed': secili ? 'true' : 'false', metin: x.ad, disabled: sabit,
                    title: sabit ? 'Şablonun etiketi (kendiliğinden eklenir)' : 'Etiketi ekle / çıkar',
                    onclick: function() { const i = on.etiketler.indexOf(x.id); if (i >= 0) on.etiketler.splice(i, 1); else on.etiketler.push(x.id); aktifCiz(); } });
            }))));
            ic.push(alan('aciklama', 'Açıklama', aciklama));
            ic.push(hata);
            ic.push(e('div', { sinif: 'dp-nf-alt' }, [
                dugme(p.calisiyor ? 'Kaydediliyor…' : 'İşi ata', function() {
                    if (!on.baslik.trim()) { hataYaz('İşin başlığını yazın.'); basGirdi.focus(); return; }
                    if (!on.sablon_id && !on.son_tarih) { hataYaz('Son günü seçin.'); gun.focus(); return; }
                    calis(async function() {
                        await istek('is/ac', { baslik: on.baslik.trim(), aciklama: on.aciklama || '', sablon_id: on.sablon_id, konu: on.konu || '', dosya_id: dp.id,
                            taraf_id: on.taraf_id, taraf_adi: on.taraf_adi || '', son_tarih: on.son_tarih || '', sorumlu_id: on.sorumlu_id, etiketler: on.etiketler,
                            uyap_karti: v.kunye.uyap || null });
                        if (d.dp !== dp) return;
                        dp.isPencere = null; bildir('İş atandı.'); dpIslerTazele();
                    });
                }, true),
                dugme('Vazgeç', kapat),
                e('span', { sinif: 'dp-not', stil: 'margin:0', metin: 'İş Listesi\'nde de görünür. UYAP\'a istek gitmez.' })]));
        } else if (p.tur === 'kapat') {
            baslik = t.onay_gerekir ? 'Onaya gönder' : 'İşi tamamla';
            if (!p.oneri) {
                const sb = dpSablonId(t.sablon_id), sn = (sb && sb.sonraki) || {};
                if (sb && sb.kontrol) ic.push(e('div', { sinif: 'dp-alt-baslik', stil: 'margin:8px 0 4px', metin: sb.kontrol }));
                ic.push(e('div', { sinif: 'dp-pk-etiket', role: 'group', 'aria-label': 'Sonuç' }, [e('span', { sinif: 'dp-not', stil: 'margin:0', metin: 'Sonuç (isteğe bağlı):' })].concat(['olumlu', 'olumsuz', 'bekliyor'].map(function(k) {
                    const ad = (sn[k] && sn[k].ad) || DP_SONUC[k];
                    return e('button', { sinif: 'dp-cip' + (p.sonuc === k ? ' sec' : ''), type: 'button', 'aria-pressed': p.sonuc === k ? 'true' : 'false', metin: ad,
                        onclick: function() { p.sonuc = p.sonuc === k ? '' : k; aktifCiz(); } });
                }))));
                const not = e('textarea', { rows: 3, maxlength: 1800, placeholder: 'Ne görüldü / ne yapıldı? (isteğe bağlı)', oninput: function(ev) { p.not = ev.target.value; } });
                not.value = p.not;
                ic.push(alan('not', 'Not', not));
                ic.push(hata);
                ic.push(e('div', { sinif: 'dp-nf-alt' }, [
                    dugme(p.calisiyor ? 'Kaydediliyor…' : baslik, function() {
                        calis(async function() {
                            const n = (p.not || '').trim();
                            if (n && !p.sonuc) await istek('is/not', { id: t.id, metin: n });
                            const r = await istek('is/durum', { id: t.id, durum: 'tamamla', sonuc: p.sonuc, not: p.sonuc ? n : '' });
                            if (d.dp !== dp) return;
                            dpIslerTazele();
                            const bitti = r.durum === 'onayda' ? 'Onaya gönderildi.' : 'İş tamamlandı.';
                            if (!r.oneri) { dp.isPencere = null; bildir(bitti, 'tamam'); aktifCiz(); return; }
                            p.oneri = r.oneri; p.bitti = bitti; p.oneriGun = r.oneri.son_tarih || dpErtesi(''); p.oneriKisi = r.oneri.sorumlu_id || t.sorumlu_id;
                            aktifCiz();
                        });
                    }, true),
                    dugme('Vazgeç', kapat)]));
            } else {
                const o = p.oneri;
                ic.push(e('div', { sinif: 'dp-pk-tamam', role: 'status', metin: p.bitti }));
                ic.push(e('div', { sinif: 'dp-alt-baslik', stil: 'margin:8px 0 4px', metin: 'Sıradaki iş' + (o.sonuc_adi ? ' (' + o.sonuc_adi + ')' : '') + ': ' + o.baslik }));
                if (o.sure_metni) ic.push(e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: 'Şablon süresi: ' + o.sure_metni }));
                ic.push(e('div', { sinif: 'dp-pk-izgara' }, [
                    alan('gun', 'Son gün', e('input', { type: 'date', value: p.oneriGun, oninput: function(ev) { p.oneriGun = ev.target.value; } })),
                    alan('sorumlu', 'Sorumlu', kisiSec(p.oneriKisi, function(x) { p.oneriKisi = x; }))]));
                ic.push(hata);
                ic.push(e('div', { sinif: 'dp-nf-alt' }, [
                    dugme(p.calisiyor ? 'Açılıyor…' : 'Sıradaki işi aç', function() {
                        if (!p.oneriGun) { hataYaz('Son günü seçin.'); return; }
                        calis(async function() {
                            await istek('is/oneriden_ac', { onceki: t.id, sablon_id: o.sablon_id, son_tarih: p.oneriGun, sorumlu_id: p.oneriKisi });
                            if (d.dp !== dp) return;
                            dp.isPencere = null; bildir('Sıradaki iş açıldı.'); dpIslerTazele();
                        });
                    }, true),
                    dugme('Gerek yok', kapat)]));
            }
        } else if (p.tur === 'aktar') {
            baslik = 'Ertesi güne aktar';
            const not = e('textarea', { rows: 3, maxlength: 2000, placeholder: 'Neden aktarılıyor? (zorunlu — ör. tebligat sonucu henüz düşmedi)', oninput: function(ev) { p.not = ev.target.value; } });
            not.value = p.not;
            ic.push(e('div', { sinif: 'dp-pk-izgara' }, [alan('gun', 'Yeni son gün', e('input', { type: 'date', value: p.gun, oninput: function(ev) { p.gun = ev.target.value; } }))]));
            ic.push(alan('not', 'Neden', not));
            if (t.onay_gerekir) ic.push(e('div', { sinif: 'dp-not', metin: 'Onaylı işte talep yöneticiye / onaylayana gider; kabul edilince son gün değişir.' }));
            ic.push(hata);
            ic.push(e('div', { sinif: 'dp-nf-alt' }, [
                dugme(p.calisiyor ? 'Gönderiliyor…' : (t.onay_gerekir ? 'Aktar / onaya gönder' : 'Aktar'), function() {
                    if (!(p.not || '').trim()) { hataYaz('Aktarma nedenini yazın.'); not.focus(); return; }
                    if (!p.gun) { hataYaz('Yeni günü seçin.'); return; }
                    calis(async function() {
                        const r = await istek('is/ertele', { id: t.id, yeni_tarih: p.gun, gerekce: p.not });
                        if (d.dp !== dp) return;
                        dp.isPencere = null; bildir(r && r.uygulandi ? 'Son gün ' + gunMetni(p.gun) + ' oldu.' : 'Aktarma talebi onaya gönderildi.'); dpIslerTazele();
                    });
                }, true),
                dugme('Vazgeç', kapat)]));
        } else if (p.tur === 'karar') {
            baslik = p.kabul ? 'İşi onayla' : 'İşi reddet';
            const not = e('textarea', { rows: 3, maxlength: 2000, placeholder: p.kabul ? 'Not (isteğe bağlı)' : 'Ne eksik? İş "devam"a döner (zorunlu)', oninput: function(ev) { p.not = ev.target.value; } });
            not.value = p.not;
            ic.push(alan('not', p.kabul ? 'Not' : 'Ret gerekçesi', not));
            ic.push(hata);
            ic.push(e('div', { sinif: 'dp-nf-alt' }, [
                dugme(p.calisiyor ? 'Kaydediliyor…' : (p.kabul ? 'Onayla' : 'Reddet'), function() {
                    const n = (p.not || '').trim();
                    if (!p.kabul && !n) { hataYaz('Ret gerekçesini yazın.'); not.focus(); return; }
                    calis(async function() {
                        if (n) await istek('is/not', { id: t.id, metin: (p.kabul ? 'Onay notu: ' : 'Ret gerekçesi: ') + n });
                        await istek('is/durum', { id: t.id, durum: p.kabul ? 'tamamla' : 'devam', sonuc: '', not: '' });
                        if (d.dp !== dp) return;
                        dp.isPencere = null; bildir(p.kabul ? 'İş onaylandı.' : 'Reddedildi; iş "devam"a döndü.'); dpIslerTazele();
                    });
                }, true),
                dugme('Vazgeç', kapat)]));
        }
        const kutu = e('div', { sinif: 'dp-pk', role: 'dialog', 'aria-modal': 'true', 'aria-label': baslik }, [
            e('div', { sinif: 'dp-pk-bas' }, [e('h3', { metin: baslik }), e('button', { sinif: 'i-d kucuk', type: 'button', metin: '✕', title: 'Kapat (Esc)', 'aria-label': 'Kapat', onclick: kapat })])].concat(ic));
        kok.appendChild(e('div', { sinif: 'dp-po', onclick: function(ev) { if (ev.target === ev.currentTarget) kapat(); } }, [kutu]));
        setTimeout(function() { const f = kutu.querySelector('textarea,input,select'); if (f && !kutu.contains(document.activeElement)) f.focus(); }, 0);
    }
    // Her sekmenin üstünde: dosyanın açık işleri (UYAP kartındaki iş bandı gibi hızlı düğmeler). Çoksa ilk ikisi; "tümü" açar.
    function dpIsSeridi() {
        const dp = d.dp;
        const acik = dp.isler ? dpAcikIsler() : [];
        const gec = acik.filter(function(t) { return t.gecikti; }).length;
        const kap = e('div', { sinif: 'dp-serit' + (gec ? ' gec' : ''), role: 'region', 'aria-label': 'Dosyanın açık işleri' });
        const goster = dp.seritAcik ? acik : acik.slice(0, 2);
        kap.appendChild(e('div', { sinif: 'dp-serit-bas' }, [
            e('b', { metin: dp.isler === null ? 'İşler okunuyor…' : acik.length ? 'Açık işler: ' + acik.length + (gec ? ' (' + gec + ' gecikti)' : '') : 'Bu dosyada açık iş yok' }),
            dp.isHata ? e('span', { sinif: 'dp-nf-hata', stil: 'margin:0', metin: dp.isHata }) : null,
            acik.length > 2 ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: dp.seritAcik ? 'Daha az' : '+' + (acik.length - 2) + ' iş daha', 'aria-expanded': dp.seritAcik ? 'true' : 'false',
                onclick: function() { dp.seritAcik = !dp.seritAcik; aktifCiz(); } }) : null,
            e('span', { sinif: 'i-bosluk' }),
            window.__cuOnayaSun ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Onaya sun…', title: 'Bu dosya için yöneticiye soru sorarak onaya sun (İş Listesi\'nde açılır)', onclick: dpOnayaSun }) : null,
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: '+ İş ata', title: 'Bu dosyaya iş ata (pencerenin içinde)', onclick: function() { dpIsAta({}); } })]));
        goster.forEach(function(t) { kap.appendChild(dpIsSatiri(t)); });
        return kap;
    }
    // Soru sorarak onaya sun (12.12.2026; isler.js `__cuOnayaSun`, is_soru.rs): form İş Listesi'nde, bu dosyaya bağlı açılır.
    function dpOnayaSun() {
        const dp = d.dp;
        const k = d.secili && d.secili.id === dp.id ? d.secili.veri.kunye : null;
        window.__cuOnayaSun({ dosya_id: dp.id, birim_adi: k ? k.birim : '', dosya_no: k ? k.dosya_no : dp.no });
    }
    // Ne yapılacak → İş listesi: bu dosyanın bütün işleri (açık + biten); açıklar üstte.
    // Açılır kart (Ne oldu bölümleri gibi): kapalıyken tek satır özet; açık / kapalı durumu pencere boyunca korunur.
    function dpIsListesi(sayfa) {
        const dp = d.dp;
        const hepsi = (dp.isler || []).filter(function(t) { return !t.ust_gorev_id; });
        const acikSay = hepsi.filter(function(t) { return DP_ACIK_DURUM.indexOf(t.durum) >= 0; }).length;
        const gecSay = hepsi.filter(function(t) { return t.gecikti; }).length;
        const ozet = dp.isler === null ? 'Okunuyor…' : !hepsi.length ? 'İş yok'
            : [acikSay + ' açık', gecSay ? gecSay + ' gecikti' : '', (hepsi.length - acikSay) + ' biten'].filter(Boolean).join(' · ');
        const kart = e('details', { sinif: 'dp-bolum dp-is-karti', 'data-bolum': 'isler', open: dp.acik.isler !== false }, [
            e('summary', {}, [e('span', { sinif: 'ad', metin: 'İş listesi' }), e('span', { sinif: 'ozet', metin: ozet }), gecSay ? dpHap('Gecikti', 'kritik') : null])]);
        kart.addEventListener('toggle', function() { dp.acik.isler = kart.open; });
        const ic = e('div', { sinif: 'dp-bolum-ic' });
        kart.appendChild(ic);
        sayfa.appendChild(kart);
        if (dp.isler === null) { ic.appendChild(e('div', { sinif: 'dp-not', metin: 'Okunuyor…' })); return; }
        const etAd = {};
        ((dp.isBen && dp.isBen.etiketler) || []).forEach(function(x) { etAd[x.id] = x.ad; });
        const sira = function(t) { return (DP_ACIK_DURUM.indexOf(t.durum) >= 0 ? '0' : '1') + (DP_ACIK_DURUM.indexOf(t.durum) >= 0 ? t.son_tarih : String(99999999 - dpGunSayi(t.tamamlanma || t.son_tarih))); };
        const l = (dp.isler || []).filter(function(t) { return !t.ust_gorev_id; }).slice().sort(function(a, b) { return sira(a).localeCompare(sira(b)); });
        if (!l.length) ic.appendChild(e('div', { sinif: 'dp-not', metin: 'Bu dosyada iş yok. "+ İş ata" ile ya da Ne oldu sekmesindeki adımlardan atanır.' }));
        else ic.appendChild(dpTablo('isler', [
            { ad: 'Durum', m: function(t) { return (DP_IS_DURUM[t.durum] || t.durum) + (t.gecikti ? ' · gecikti' : ''); }, s: sira,
              h: function(t) { return dpHap((DP_IS_DURUM[t.durum] || t.durum) + (t.gecikti ? ' · ' + t.gecikme_gun + ' gün gecikti' : ''), t.gecikti ? 'kritik' : DP_ACIK_DURUM.indexOf(t.durum) >= 0 ? 'bilgi' : 'notr'); } },
            { ad: 'İş', m: function(t) { return t.baslik + ' ' + (t.aciklama || ''); },
              h: function(t) { return e('div', {}, [e('b', { metin: t.baslik }), t.aciklama ? e('div', { sinif: 'alt', metin: t.aciklama.length > 160 ? t.aciklama.slice(0, 160) + '…' : t.aciklama }) : null]); } },
            { ad: 'Etiket', m: function(t) { return (t.etiketler || []).map(function(i) { return etAd[i] || ''; }).filter(Boolean).join(', '); } },
            { ad: 'Sorumlu', m: function(t) { return t.sorumlu_adi || ''; } },
            { ad: 'Son gün', m: function(t) { return gunMetni(t.son_tarih); }, s: function(t) { return t.son_tarih; } },
            { ad: 'Sonuç', m: function(t) { return [t.sonuc ? DP_SONUC[t.sonuc] || t.sonuc : '', t.sonuc_notu, t.tamamlanma ? 'bitti ' + gunMetni(t.tamamlanma) : ''].filter(Boolean).join(' · '); } },
            { ad: 'İşlem', m: function() { return ''; }, h: function(t) { const b = dpIsDugmeleri(t); return b.length ? e('div', { sinif: 'dp-is-d' }, b) : null; } }
        ], l));
        ic.appendChild(e('div', { sinif: 'dp-is-alt' }, [
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: '+ İş ata', onclick: function() { dpIsAta({}); } }),
            window.__cuOnayaSun ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Onaya sun…', title: 'Bu dosya için yöneticiye soru sorarak onaya sun (İş Listesi\'nde açılır)', onclick: dpOnayaSun }) : null,
            e('span', { sinif: 'dp-not', stil: 'margin:0', metin: 'Bu dosyaya bağlı işler (UYAP kartından ya da İş Listesi\'nden açılanlar dahil). UYAP\'a istek gitmez.' })]));
    }
    // Kesinleşme: borçlunun aşamasına göre sıradaki adım (mevcut hazır şablonlar). Dönüş: [{anahtar, son_tarih?}].
    function dpKesAdimlari(x, k) {
        if (k.talimat) return [];
        const a = x.asama || '', kd = x.kesinlesme_durumu || '';
        if (a === 'kesinlesti' || kd === 'kesinlesti' || a === 'itiraz' || a === 'durduruldu') return [];
        if (!a || a === 'takip_talebi' || a === 'odeme_emri' || a === 'teb_olusturuluyor') return [{ anahtar: 'h-odeme-emri' }];
        if (a === 'ptt_veriliyor') return [{ anahtar: 'h-ptt-teslim' }];
        if (a === 'teblige_cikti') return [{ anahtar: 'h-teblig-durum' }];
        if (a === 'iade') return [{ anahtar: 'h-mazbata' }];
        if (a === 'teblig') {
            const l = [{ anahtar: 'h-mazbata' }];
            // Kesinleşme tarihi hatırlatması: son günü kesinleşme günü (geçtiyse bugün).
            if (x.kesinlesme_tarihi) l.unshift({ anahtar: 'h-kes-tarih', son_tarih: x.kesinlesme_tarihi < dpBugun() ? dpBugun() : x.kesinlesme_tarihi, ek: gunMetni(x.kesinlesme_tarihi) });
            return l;
        }
        return [];
    }
    // Adım hücresi: o konudaki açık işler (hızlı düğmeleriyle) + açık işi olmayan adımlar için "İş ata" + "Kontrol et".
    // zincir: adımların sırası. Açık iş zincirde duruma göre önerilen adımdan ilerideyse (ör. sıradaki iş zaten açıldı)
    // geri adımlar önerilmez; gerideyse "sıradaki adım" ipucu çıkar (aşama ilerlemiş, açık iş tamamlanmalı).
    function dpAdimHucresi(isler, adimlar, on, kontrol, zincir) {
        const kap = e('div', { sinif: 'dp-adim' });
        isler.forEach(function(t) { kap.appendChild(dpIsSatiri(t)); });
        const isAnahtarlari = isler.map(dpIsAnahtari);
        const sira = function(a) { return zincir ? zincir.indexOf(a) : -1; };
        const enIleri = Math.max.apply(null, [-1].concat(isAnahtarlari.map(sira)));
        if (enIleri >= 0) adimlar = adimlar.filter(function(a) { return sira(a.anahtar) > enIleri; });
        const ilk = adimlar[0];
        if (isler.length && ilk && isAnahtarlari.indexOf(ilk.anahtar) < 0 && enIleri >= 0) {
            const sb = dpSablon(ilk.anahtar);
            kap.appendChild(e('div', { sinif: 'dp-not', stil: 'margin-top:2px', metin: 'Duruma göre sıradaki adım: ' + (sb ? sb.baslik : ilk.anahtar) + '. Açık işi tamamlayınca sıradaki iş önerilir.' }));
        }
        const dugmeler = [];
        adimlar.forEach(function(a) {
            if (isAnahtarlari.indexOf(a.anahtar) >= 0) return;
            const sb = dpSablon(a.anahtar);
            if (!sb && d.dp.isBen) return;   // şablon pasife alınmış
            dugmeler.push(e('button', { sinif: 'i-d kucuk' + (dugmeler.length || isler.length ? '' : ' ana'), type: 'button', 'data-adim': a.anahtar,
                metin: 'İş ata: ' + (sb ? sb.baslik : a.anahtar) + (a.son_tarih ? ' (' + gunMetni(a.son_tarih) + ')' : ''),
                title: sb ? (sb.kontrol || sb.aciklama || '') : '',
                onclick: function() { dpIsAta(Object.assign({}, on, { anahtar: a.anahtar, son_tarih: a.son_tarih || '', ek: a.ek || on.ek || '' })); } }));
        });
        if (kontrol) dugmeler.push(kontrol);
        if (dugmeler.length) kap.appendChild(e('div', { sinif: 'dp-is-d' }, dugmeler));
        return kap.childNodes.length ? kap : null;
    }
    function dpKontrolDugmesi(k, kesinlesme) {
        const calisiyor = dosyaIsSuruyor(k.id);
        return e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kontrol et', disabled: calisiyor,
            title: calisiyor ? 'Bu dosyada süren bir işlem var' : kesinlesme
                ? 'UYAP\'tan alır: taraflar, tebligatlar (evrak listesi 1 istek + yeni tebligat belgesi başına 1 + PTT sorgusu) ve UYAP\'ta kesinleşmesi henüz görülmemiş borçluların kesinleşme durumu. Sorgu hakkı harcamaz.'
                : 'Tebligatları UYAP\'tan alır: evrak listesi 1 istek + yeni tebligat belgesi başına 1 + PTT sorgusu. Haciz adımları da aynı listeden güncellenir. Sorgu hakkı harcamaz.',
            onclick: function() { dosyaGuncelle(k.id, kesinlesme ? { taraf: true, tebligat: true, kesinlesme: true } : { taraf: false, tebligat: true }); } });
    }
    // Sorgu türü → haciz kalemi (haciz_zincir.kalem). SGK: çalışan kaydı varsa maaş.
    function dpHacizKalemi(tur, son) {
        if (tur === 'banka') return 'banka';
        if (tur === 'arac') return 'arac';
        if (tur === 'tapu') return 'tasinmaz';
        if (tur === 'posta_ceki') return 'posta_ceki';
        if (tur === 'icra_dosyasi') return 'alacak';
        if (tur === 'sgk_haciz') return 'sgk';
        if (tur === 'sgk') return (son.altlar || []).some(function(a) { return (a.alt === 'ssk_calisan' || a.alt === 'kamu_calisan') && a.durum === 'var'; }) ? 'maas' : null;
        return null;
    }
    const DP_KALEM_ADI = { banka: 'Banka', arac: 'Araç', tasinmaz: 'Taşınmaz', posta_ceki: 'Posta çeki', alacak: 'Dosya alacağı', sgk: 'SGK', maas: 'Maaş' };
    // Haciz talebi durumu (dosya düzeyinde: haciz adımlarında borçlu ayrımı yok). Sorgudan sonraki en yeni talep.
    function dpHacizTalebi(kalem, sorguIso, hz) {
        const l = ((hz && hz.zincirler) || []).filter(function(z) { return z.tur === kalem && z.talep_iso; })
            .sort(function(a, b) { return String(b.talep_iso).localeCompare(String(a.talep_iso)); });
        const z = l[0] || null;
        if (z && (!sorguIso || z.talep_iso >= sorguIso)) return { gonderildi: true, z: z, metin: 'Gönderildi ' + z.talep_gunu + (z.grup_etiket ? ' · ' + z.grup_etiket : '') };
        return { gonderildi: false, z: z, metin: z ? 'Gönderilmedi (son talep ' + z.talep_gunu + ', sorgudan önce)' : 'Gönderilmedi' };
    }
    // Programdan gönderilen talepler (sunucu: sorgu sonucunun "program" alanı; yeniden eskiye). Kalem başına son kayıt.
    function dpProgramKaydi(son, anahtar) {
        return ((son && son.program) || []).find(function(g) { return (g.anahtarlar || []).indexOf(anahtar) >= 0; }) || null;
    }
    // Gitti sayılır: gönderildi ya da ulaştığı bilinmiyor (yeniden göndermek çift talep olabilir).
    function dpProgramGitti(g) { return !!g && (g.sonuc === 'gonderildi' || g.sonuc === 'belirsiz'); }
    function dpProgramHap(g) {
        if (!g) return null;
        if (g.sonuc === 'gonderildi') return dpHap('Programdan gönderildi ' + gunMetni(g.gun), 'iyi');
        return dpHap('Son deneme ' + gunMetni(g.gun) + ': ' + ({ red: 'UYAP reddetti', engel: 'gönderilmedi', belirsiz: 'ulaştı mı bilinmiyor' }[g.sonuc] || g.sonuc), 'uyari');
    }
    // Süren (düşmemiş, kaldırılmamış, reddedilmemiş) haciz zincirleri, yeniden eskiye; sorgu tarihinden bağımsız
    // (05.12.2026 kullanıcı: haciz uygulanmış ve düşmemişse yeniden talep düğmesi yanıltır).
    const DP_HZ_SUREN = { karar: 1, islem: 1, 'var': 1, uzere: 1 };
    function dpSurenZincirler(kalem, hz) {
        return ((hz && hz.zincirler) || []).filter(function(z) { return z.tur === kalem && DP_HZ_SUREN[z.grup]; })
            .sort(function(a, b) { return String(b.talep_iso || '').localeCompare(String(a.talep_iso || '')); });
    }
    // Kalemin seçilebilir kayıtlarının anahtarları (alacak: dosyalar; araç / taşınmaz / SGK: DP_VARLIK).
    function dpKalemAnahtarlari(kalem, son) {
        if (kalem === 'alacak') return (son.dosyalar || []).map(function(f) { return f.anahtar; }).filter(Boolean);
        const c = DP_VARLIK[kalem];
        return c ? c.liste(son).map(c.anahtar) : [];
    }
    // Haciz adımı önerisi: talep → tensip → (banka, özel işveren maaşı, araç, taşınmaz) tebligat oluşturuldu / PTT / tebliğ.
    function dpHacizAdimlari(kalem, ht, kamu) {
        if (!ht.gonderildi) return [{ anahtar: 'h-hz-talep' }];
        const z = ht.z, dk = z.durum_kod || '';
        if (dk === 'karar_bekleniyor') return [{ anahtar: 'h-hz-tensip' }];
        if (dk === 'reddedildi') return [{ anahtar: 'h-hz-talep' }];
        const tebligatli = kalem === 'banka' || kalem === 'arac' || kalem === 'tasinmaz' || (kalem === 'maas' && !kamu);
        if (!tebligatli) return [];
        if (dk === 'tebligat_bekleniyor' || ((dk === 'islem_bekleniyor' || dk === 'yazi_gonderildi') && !z.tebligat_sayi)) return [{ anahtar: 'h-hz-teb-olustu' }];
        if (dk === 'teblig_bekleniyor') return [{ anahtar: z.asama === 'olusturuldu' ? 'h-hz-ptt' : 'h-hz-teblig' }];
        return [];
    }
    // Maaş satırı: işveren başına alt hücre (durum, sıradaki adım, o işverenin işleri). Konu "haciz:maas:<işveren anahtarı>".
    function dpMaasHucresi(r, k) {
        const kap = e('div', { sinif: 'dp-adim' }, [e('div', { sinif: 'dp-kalem', metin: 'Maaş haczi' })]);
        const x = { bag: r.bag, ad: r.borclu };
        r.isverenler.forEach(function(v) {
            const konu = 'haciz:maas:' + v.anahtar;
            const isler = dpAcikIsler().filter(function(t) { return (t.konu === konu || (t.konu === 'haciz:maas' && r.isverenler.length === 1)) && dpBorcluIsi(t, x, r.tekBorclu); });
            const z = v.zincir || {};
            const adimlar = v.durum === 'belirsiz' ? [] : dpHacizAdimlari('maas', { gonderildi: v.durum === 'gonderildi', z: { durum_kod: z.durum_kod, tebligat_sayi: z.tebligat_sayi, asama: v.tebligat && v.tebligat.asama } }, v.kamu);
            if (v.program && v.program.sonuc === 'gonderildi' && !v.zincir) adimlar.splice(0, adimlar.length, { anahtar: 'h-hz-tensip' });
            const dm = maasDurumu(v);
            kap.appendChild(e('div', { sinif: 'dp-maas-isv' }, [e('b', { metin: v.unvan }), dpHap(dm[0], dm[1])]));
            const hucre = dpAdimHucresi(isler, adimlar, { konu: konu, taraf_id: r.bag, taraf_adi: r.borclu, ek: v.unvan, aciklama: v.talep_metni }, null, DP_HZ_ADIM);
            if (hucre) kap.appendChild(hucre);
            if (v.durum === 'belirsiz') kap.appendChild(e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: 'Hangi işverene gittiği belge okununca belli olur.' }));
        });
        kap.appendChild(e('div', { sinif: 'dp-is-d' }, [
            r.isverenler.some(maasGonderilebilir) ? e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Maaş haczi gönder…', 'data-haciz-gonder': 'maas',
                title: 'Ne yapılacak sekmesindeki plan kutusunu açar (masraf, istek sayısı, onay)',
                onclick: function() { maasPlaniAc(r.isverenler.filter(maasGonderilebilir)[0]); } }) : null,
            dpKontrolDugmesi(k, false)]));
        return kap;
    }
    function dpHacizHucresi(r, k, hz) {
        if (r.kalem === 'maas' && (r.isverenler || []).length) return dpMaasHucresi(r, k);
        const x = { bag: r.bag, ad: r.borclu };
        const tek = r.tekBorclu;
        const isler = dpAcikIsler().filter(function(t) { return (t.konu === 'haciz:' + r.kalem || (!t.konu && DP_HZ_ADIM.indexOf(dpIsAnahtari(t)) >= 0 && r.kalemSayisi === 1)) && dpBorcluIsi(t, x, tek); });
        const on = { konu: 'haciz:' + r.kalem, taraf_id: r.bag, taraf_adi: r.borclu, ek: DP_KALEM_ADI[r.kalem] || r.kalem };
        const kap = dpAdimHucresi(isler, r.adimlar, on, null, DP_HZ_ADIM) || e('div', { sinif: 'dp-adim' });
        kap.insertBefore(e('div', { sinif: 'dp-kalem', metin: (DP_KALEM_ADI[r.kalem] || r.kalem) + ' haczi' }), kap.firstChild);
        const dugmeler = [];
        // Banka haczi programdan gönderilir (01.12.2026): plan kutusu Sorgu sonuçlarının başında açılır.
        if (!r.talep.gonderildi && r.kalem === 'banka') dugmeler.push(e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Bankalara haciz gönder…', 'data-haciz-gonder': 'banka',
            title: 'Haciz gitmemiş bankaları gösterir; tek talep, tek e-imza. Önce plan kutusu (masraf ve istek sayısı).', onclick: function() { dpBankaPlaniAc(r.bag); } }));
        else if (!r.talep.gonderildi && DP_VARLIK[r.kalem]) dugmeler.push(e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: DP_VARLIK[r.kalem].dugme + '…', 'data-haciz-gonder': r.kalem,
            title: 'Ne yapılacak sekmesinde plan kutusunu açar: seçin, önizleyin, onaylayıp gönderin.', onclick: function() { dpVarlikPlaniAc(r.kalem, r.bag); } }));
        else if (!r.talep.gonderildi && r.kalem === 'alacak') dugmeler.push(e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Dosya alacağına haciz gönder…', 'data-haciz-gonder': 'alacak',
            title: 'Ne yapılacak sekmesinde plan kutusunu açar: dosyaları seçin, önizleyin, onaylayıp gönderin.', onclick: function() { dpAlacakPlaniAc(r.bag); } }));
        else if (!r.talep.gonderildi) dugmeler.push(e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Haciz talebi gönder', 'data-haciz-gonder': r.kalem,
            title: 'Henüz yazılmadı: haciz talebi şimdilik UYAP\'tan gönderilir. Gönderildikten sonra evrak listesi alınınca burada "gönderildi" görünür.',
            onclick: function() { bildir('Haciz talebi gönderme henüz yazılmadı. Talebi UYAP\'tan gönderin; evrak listesi alınınca burada "gönderildi" görünür.'); } }));
        // Öteki adımlar (sıradaki öneriden başka): kullanıcı istediği adımı atar.
        const digerleri = DP_HZ_ADIM.filter(function(a) { return !r.adimlar.some(function(x) { return x.anahtar === a; }) && dpSablon(a); });
        if (digerleri.length) dugmeler.push(e('select', { sinif: 'dp-adim-sec', 'aria-label': 'Başka haciz adımı için iş ata', onchange: function(ev) {
            const a = ev.target.value; ev.target.value = '';
            if (a) dpIsAta(Object.assign({}, on, { anahtar: a }));
        } }, [e('option', { value: '', metin: 'Başka adım…' })].concat(digerleri.map(function(a) { return e('option', { value: a, metin: dpSablon(a).baslik }); }))));
        dugmeler.push(dpKontrolDugmesi(k, false));
        kap.appendChild(e('div', { sinif: 'dp-is-d' }, dugmeler));
        return kap;
    }
    // ── PDF (30.11.2026): Nedir ve / veya Ne oldu, pencerede görünen içerik. Sekmeler ekran dışında yeniden çizilir (bütün
    // bölümler açık, tablo süzgeci yok); düğmeler, formlar, süzgeç kutuları atılır; model dosya_pdf.rs'de UDF → PDF olur.
    // UYAP'a istek gitmez, bir şey kaydedilmez.
    const DP_PDF_ATLA = '.dp-ipucu,button,.dp-adim-sec,input,textarea,datalist,script,style,svg,.dp-atla,.dp-nf,.dp-pk,.dp-po,.dp-is-d,.dp-mali-al,.dp-pdf,.dp-sayi,.i-eylem,.dp-adim-sec,.i-dosya-is';
    const DP_PDF_SATIRICI = /^(B|STRONG|I|EM|SPAN|SMALL|A|LABEL|CODE|SUB|SUP)$/;
    function dpPdfMetin(el) {
        if (el.nodeType === 3) return el.nodeValue;
        if (el.nodeType !== 1 || el.matches(DP_PDF_ATLA)) return '';
        if (el.tagName === 'BR') return '\n';
        if (el.tagName === 'SELECT') { const o = el.options[el.selectedIndex]; return o ? o.text : ''; }   // seçili değer (ör. büro durumu)
        let m = '';
        el.childNodes.forEach(function(c) {
            const x = dpPdfMetin(c);
            if (!x) return;
            if (c.nodeType === 1 && !DP_PDF_SATIRICI.test(c.tagName)) m += '\u0001' + x + '\u0001';
            // Yan yana satır içi öğeler ekranda kenar payıyla ayrılır: metinde de bir boşluk.
            else m += (c.nodeType === 1 && m && !/\s$/.test(m) && !/^\s/.test(x) ? ' ' : '') + x;
        });
        return m;
    }
    function dpPdfTemiz(m) {
        return String(m || '').replace(/[ \t\r\f\v ]+/g, ' ').replace(/ *\u0001[ \u0001]*/g, '\u0001').replace(/^\u0001+|\u0001+$/g, '')
            .replace(/\u0001/g, ' · ').replace(/ · \n|\n · /g, '\n').trim();
    }
    function dpPdfModel(kok) {
        const out = [];
        const bas = function(t, m) { m = dpPdfTemiz(m); if (m) out.push({ t: t, m: m }); };
        const tablo = function(t) {
            const bas = t.tHead ? Array.prototype.map.call(t.tHead.querySelectorAll('th,td'), function(th) {
                const b = th.querySelector('button');
                return dpPdfTemiz(b ? b.textContent : dpPdfMetin(th)).replace(/ [▲▼]$/, '');
            }) : [];
            const satirlar = [];
            Array.prototype.forEach.call(t.rows, function(tr) {
                if (t.tHead && tr.parentNode === t.tHead) return;
                satirlar.push(Array.prototype.map.call(tr.cells, function(td) { const m = dpPdfTemiz(dpPdfMetin(td)); return m === '—' ? '' : m; }));
            });
            if (!satirlar.length) return;
            const n = Math.max.apply(null, [bas.length].concat(satirlar.map(function(r) { return r.length; })));
            const tut = [];
            for (let i = 0; i < n; i++) if (satirlar.some(function(r) { return r[i]; })) tut.push(i);   // boş sütun (işlem düğmeleri) atılır
            out.push({ t: 'tablo', b: bas.length ? tut.map(function(i) { return bas[i] || ''; }) : [], s: satirlar.map(function(r) { return tut.map(function(i) { return r[i] || ''; }); }) });
        };
        const gez = function(el) {
            Array.prototype.forEach.call(el.children, function(c) {
                if (c.matches(DP_PDF_ATLA)) return;
                const tag = c.tagName;
                if (tag === 'TABLE') { tablo(c); return; }
                if (c.classList.contains('sat') && c.children.length >= 2) {
                    const kv = [dpPdfTemiz(dpPdfMetin(c.children[0])), dpPdfTemiz(dpPdfMetin(c.children[1]))];
                    const son = out[out.length - 1];
                    if (son && son.t === 'kv') son.s.push(kv); else out.push({ t: 'kv', s: [kv] });
                    return;
                }
                if (tag === 'SUMMARY') {
                    const ad = c.querySelector('.ad');
                    if (ad) {
                        bas('h2', ad.textContent);
                        const oz = c.querySelector('.ozet');
                        if (oz && dpPdfTemiz(oz.textContent)) out.push({ t: 'p', m: dpPdfTemiz(oz.textContent), k: true });
                    } else bas('h3', dpPdfMetin(c));
                    return;
                }
                if (tag === 'H2' || tag === 'H3') { bas('h2', dpPdfMetin(c)); return; }
                if (tag === 'H4' || c.matches('.dp-alt-baslik,.hz-bolum,.hz-alt-baslik,.dp-sgk-baslik,.hz-kart-bas')) { bas('h3', dpPdfMetin(c)); return; }
                if (!c.querySelector('div,p,table,ul,ol,li,section,details,summary,h2,h3,h4')) {
                    const m = dpPdfTemiz(dpPdfMetin(c));
                    if (m) out.push({ t: 'p', m: m, k: c.matches('.dp-not,.alt') });
                    return;
                }
                gez(c);
            });
        };
        gez(kok);
        return out;
    }
    function dpPdfDugmeleri(s, sekme) {
        const ad = sekme === 'nedir' ? 'Nedir' : 'Ne oldu';
        return [
            e('button', { sinif: 'i-d kucuk', type: 'button', 'data-pdf': sekme, metin: ad + ' PDF',
                title: 'Bu sekmeyi PDF olarak indir (bütün bölümler açık; düğmeler ve formlar olmadan). UYAP\'a istek atmaz.',
                onclick: function(ev) { dpPdfIndir(s, [sekme], ev.currentTarget); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', 'data-pdf': 'ikisi', metin: 'Nedir + Ne oldu PDF',
                title: 'Nedir ve Ne oldu sekmelerini tek PDF olarak indir. UYAP\'a istek atmaz.',
                onclick: function(ev) { dpPdfIndir(s, ['nedir', 'oldu'], ev.currentTarget); } })];
    }
    function dpPdfIcerik(s, sekmeler) {
        const dp = d.dp, eskiTablo = dp.tablolar;
        let bloklar = [];
        try {
            dp.tablolar = {}; dp.pdf = true;
            sekmeler.forEach(function(sk) {
                const kap = e('div', {});
                // Dava dosyası kendi bölümleriyle (15.12.2026).
                if (davaMi(s.veri.kunye)) { if (sk === 'nedir') dvNedir(kap, s); else dvOldu(kap, s); }
                else if (sk === 'nedir') dpNedir(kap, s); else dpOldu(kap, s);
                bloklar.push({ t: 'h1', m: sk === 'nedir' ? 'Nedir' : 'Ne oldu' });
                bloklar = bloklar.concat(dpPdfModel(kap));
            });
        } finally { dp.tablolar = eskiTablo; dp.pdf = false; }
        return bloklar;
    }
    async function dpPdfIndir(s, sekmeler, dugme) {
        const k = s.veri.kunye;
        const adlar = sekmeler.map(function(x) { return x === 'nedir' ? 'Nedir' : 'Ne oldu'; }).join(' ve ');
        const simdi = new Date(), iki = function(x) { return String(x).padStart(2, '0'); };
        const zaman = iki(simdi.getDate()) + '.' + iki(simdi.getMonth() + 1) + '.' + simdi.getFullYear() + ' ' + iki(simdi.getHours()) + ':' + iki(simdi.getMinutes());
        const ad = (k.birim + ' ' + k.dosya_no + ' ' + adlar).replace(/[\\/:*?"<>|]+/g, '-').trim() + '.pdf';
        const model = {
            ust: 'Çoklu UYAP · Dosya özeti · ' + adlar,
            baslik: k.dosya_no + ' · ' + k.birim,
            alt: [k.tur, k.acik ? 'UYAP: Açık' : 'UYAP: ' + (k.durum || 'Kapalı'), 'Büro: ' + (k.islem_durumu_etiket || ''), adlar, 'Hazırlandı: ' + zaman].filter(Boolean).join(' · '),
            sayfa_alti: k.dosya_no + ' · ' + k.birim, dosya_adi: ad.replace(/\.pdf$/, ''), bloklar: dpPdfIcerik(s, sekmeler) };
        if (dugme) { dugme.disabled = true; dugme.textContent = 'Hazırlanıyor…'; }
        try {
            let r;
            try {
                r = await fetch(UC + 'dosya_pdf', { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(model) });
            } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
            if (!r.ok) { let m = 'PDF hazırlanamadı (' + r.status + ').'; try { m = (await r.json()).error || m; } catch (x) {} throw new Error(m); }
            const url = URL.createObjectURL(await r.blob());
            const a = e('a', { href: url, download: ad, 'data-uyap-internal': '1', stil: 'display:none' });
            document.body.appendChild(a); a.click(); a.remove();
            setTimeout(function() { URL.revokeObjectURL(url); }, 30000);
            bildir('PDF indirildi: ' + ad);
        } catch (x) { bildir(x.message, 'hata'); }
        if (dugme && dugme.isConnected) aktifCiz();
    }
    // Görev çubuğu (diğer pencereler gibi): pencere küçülünce durum yerinde kalır; düğmeye basınca geri gelir.
    function dpOnde() { return !!(d.dp && !d.dp.kucuk && gorunum === 'acik' && !kartAcikMi() && d.secili && d.secili.id === d.dp.id); }
    // Pencere kapanınca seçim de kalkar: yenileme yolları (seciliyiTazele, toplu iş sonu) pencereyi yeniden açmasın.
    // Başka sayfadan (Dava Takip) açılan pencere kapanınca o sayfaya dönülür (`__cuDosyaPenceresi(id, geri)`).
    function dpKapat() {
        const geri = d.dp && d.dp.geri;
        d.dp = null; d.secili = null; aktifCiz(); gorevGuncelle(true);
        if (typeof geri === 'function') { try { geri(); } catch (x) {} }
    }
    function dpKucult() { if (!d.dp) return; d.dp.kucuk = true; d.dp.isPencere = null; aktifCiz(); gorevGuncelle(true); }
    function dpGorevTikla() {
        if (!d.dp) return;
        if (dpOnde()) { dpKucult(); return; }
        d.dp.kucuk = false;
        if (gorunum !== 'acik' || kartAcikMi()) ac(true);
        if (!d.secili || d.secili.id !== d.dp.id) dosyaAc(d.dp.id); else aktifCiz();
        gorevGuncelle(true);
    }
    async function dpBaglariAl(id) {
        let b;
        try { b = await istek('baglar?durum=hepsi&dosya=' + id); } catch (x) { b = { hata: x.message }; }
        if (d.dp && d.dp.id === id) { d.dp.baglar = b; aktifCiz(); }
    }
    function dpHap(m, ton) { return e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-' + ton + '-zemin);color:var(--cu-d-' + ton + '-yazi)', metin: m }); }
    function dpSat(a, b, ek) { return e('div', { sinif: 'sat' }, [e('span', { metin: a }), e('b', { title: ek || '', metin: b || '—' })]); }
    // Tablo: başlığa basınca sıralanır (yeniden basınca ters), başlıktaki kutuya yazınca içinde geçenler kalır.
    // sutunlar: [{ ad, m: satır → metin (süzgeç / sıralama), h: satır → öğe (yoksa metin), s: satır → sıralama değeri }]
    function dpTablo(anahtar, sutunlar, satirlar, secenek) {
        const depo = d.dp && d.dp.tablolar ? d.dp.tablolar : (d.tablolar || (d.tablolar = {}));
        const st = depo[anahtar] || (depo[anahtar] = { sira: -1, azalan: false, suz: {} });
        const kap = e('div', { sinif: 'dp-tablo-kap' });
        const govdeT = e('tbody', {});
        const sayi = e('div', { sinif: 'dp-sayi' });
        const kucuk = function(x) { return String(x == null ? '' : x).toLocaleLowerCase('tr-TR'); };
        const basliklar = sutunlar.map(function(c, i) {
            const kutu = e('input', { type: 'search', value: st.suz[i] || '', 'aria-label': c.ad + ' süzgeci', placeholder: 'süz' });
            kutu.addEventListener('input', function() { st.suz[i] = kutu.value; doldur(); });
            const dugme = e('button', { type: 'button', metin: c.ad + (st.sira === i ? (st.azalan ? ' ▼' : ' ▲') : ''), title: 'Sırala',
                onclick: function() { st.azalan = st.sira === i ? !st.azalan : false; st.sira = i; basliklar.forEach(function(b, j) { b.firstChild.textContent = sutunlar[j].ad + (st.sira === j ? (st.azalan ? ' ▼' : ' ▲') : ''); }); doldur(); } });
            return e('th', { scope: 'col' }, [dugme, kutu]);
        });
        function doldur() {
            let l = satirlar.filter(function(r) {
                return sutunlar.every(function(c, i) { const q = kucuk(st.suz[i]).trim(); return !q || kucuk(c.m(r)).indexOf(q) >= 0; });
            });
            if (st.sira >= 0) {
                const c = sutunlar[st.sira], deger = c.s || c.m;
                l = l.slice().sort(function(a, b) {
                    const x = deger(a), y = deger(b);
                    const r = (typeof x === 'number' && typeof y === 'number') ? x - y : String(x == null ? '' : x).localeCompare(String(y == null ? '' : y), 'tr', { numeric: true });
                    return st.azalan ? -r : r;
                });
            }
            govdeT.textContent = '';
            const tikla = secenek && secenek.tikla;
            l.forEach(function(r) {
                const tr = e('tr', tikla ? { sinif: 'tik', tabindex: '0', title: secenek.ipucu || '' } : {}, sutunlar.map(function(c) { const h = c.h ? c.h(r) : null; return e('td', {}, [h || (c.m(r) || '—')]); }));
                if (tikla) {
                    tr.addEventListener('click', function() { tikla(r); });
                    tr.addEventListener('keydown', function(ev) { if (ev.key === 'Enter') tikla(r); });
                }
                govdeT.appendChild(tr);
            });
            sayi.textContent = l.length === satirlar.length ? satirlar.length + ' satır' : l.length + ' / ' + satirlar.length + ' satır';
        }
        doldur();
        kap.appendChild(e('table', { sinif: 'dp-tablo' }, [e('thead', {}, [e('tr', {}, basliklar)]), govdeT]));
        kap.appendChild(sayi);
        return kap;
    }
    // "Gün.Ay.Yıl" ya da "Yıl-Ay-Gün" → sıralanabilir sayı.
    function dpGunSayi(g) {
        const m = String(g || '').match(/(\d{2})[./](\d{2})[./](\d{4})/) || null;
        if (m) return Number(m[3] + m[2] + m[1]);
        const i = String(g || '').match(/(\d{4})-(\d{2})-(\d{2})/);
        return i ? Number(i[1] + i[2] + i[3]) : 0;
    }

    // ── Dava kipi (15.12.2026; plan docs/claude-notlar/planlar/dava-dosya-penceresi.md, Aşama 2) ──
    // Yargı türü icra (2) olmayan dosya aynı pencerede açılır. Ortak parçalar aynen: iş listesi, iletişim notları, taraf
    // telefonları, belge penceresi, PDF. İcraya özgü bölümler (borçlu, kesinleşme, tebligat takibi, haciz, hesap, 121)
    // yok. Dava verisi /__cu__/veri/is/dava_dosya (dava_api.rs): UYAP ayrıntısı, duruşmalar, süreler, kararlar. Duruşma /
    // süre / karar formu Dava Takip sayfasınınki (dava.js, window.__cuDavaFormu). Pencereyi açmak UYAP'a istek atmaz;
    // "Dosyayı UYAP'tan al" tek dosya işidir (icra_guncelle Mod::Dosya; dava dosyası mahkeme türü koduyla aranır):
    // bulma 1 (gerekirse kapalı listede 1 daha) + ayrıntı 1 + taraflar 1 + safahat 1 + evrak listesi 1.
    function davaMi(k) { return !!k && k.yargi_kod != null && k.yargi_kod !== 2; }
    const DV_ISTEK = 5;
    function dvGun(iso) {
        const m = /^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?/.exec(iso || '');
        return m ? m[3] + '.' + m[2] + '.' + m[1] + (m[4] && !(m[4] === '00' && m[5] === '00') ? ' ' + m[4] + ':' + m[5] : '') : '';
    }
    function dvElle(k) { return /^elle-/.test(String((k.uyap && k.uyap.birimId) || '')); }
    // Sıradaki duruşma: bizim kayıtlarımızdan (bekleyen, bugün ya da sonra), yoksa UYAP ayrıntısındaki tarih.
    function dvSonraki(dv) {
        const bugun = dpBugun();
        const l = ((dv && dv.durusmalar) || []).filter(function(x) { return x.durum === 'bekliyor' && x.tarih >= bugun; })
            .sort(function(a, b) { return (a.tarih + (a.saat || '')).localeCompare(b.tarih + (b.saat || '')); });
        if (l.length) return dvGun(l[0].tarih) + (l[0].saat ? ' ' + l[0].saat : '') + ' · ' + (l[0].tur_etiket || 'Duruşma');
        const det = dv && dv.detay;
        return det && det.sonraki_durusma ? dvGun(det.sonraki_durusma) + ' (UYAP ayrıntısı)' : '';
    }
    // "Dosyayı UYAP'tan al": önce plan kutusu (istek sayısı; DESIGN.md), sonra tek dosya işi.
    function dvAlKutusu(k, ana) {
        const dp = d.dp, calisiyor = dosyaIsSuruyor(k.id), elle = dvElle(k);
        const kap = e('div', { sinif: 'dp-mali-al' });
        if (!dp.dvPlan) {
            kap.appendChild(e('button', { sinif: 'i-d kucuk' + (ana ? ' ana' : ''), type: 'button', metin: 'Dosyayı UYAP\'tan al (' + DV_ISTEK + ' istek)', disabled: calisiyor || elle,
                title: elle ? 'Elle eklenen dosya UYAP\'ta aranamaz. Dava Takip\'te dosya listesini UYAP\'tan alınca UYAP kaydıyla birleşir.'
                    : calisiyor ? 'Bu dosyada süren bir işlem var' : 'Ayrıntı, taraflar, safahat ve evrak listesi alınır; dosyaya hiçbir şey gönderilmez.',
                onclick: function() { dp.dvPlan = true; aktifCiz(); } }));
            return kap;
        }
        kap.classList.add('sg-kutu');
        kap.setAttribute('role', 'group');
        kap.setAttribute('aria-label', 'Dosyayı UYAP\'tan alma planı');
        kap.appendChild(e('div', { stil: 'font-weight:600', metin: 'Bu dosya: UYAP\'a ' + DV_ISTEK + ' istek' }));
        kap.appendChild(e('div', { sinif: 'dp-not', stil: 'margin-top:2px', metin: 'Dosyayı bulma 1 (kapalıysa 1 daha) + dava ayrıntısı 1 + taraflar 1 + safahat 1 + evrak listesi 1. '
            + 'Sorgu hakkı harcamaz, dosyaya hiçbir şey gönderilmez, belge indirilmez. Alınanlar saklanır; pencere yeniden açılınca UYAP\'a gitmeden görünür.' }));
        kap.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'UYAP\'tan al (' + DV_ISTEK + ' istek)', disabled: calisiyor,
                onclick: async function() {
                    dp.dvPlan = false;
                    await dosyaGuncelle(k.id, { taraf: true, tebligat: false, safahat: true, belge: { liste: true } });
                    if (d.dp === dp) { dp.isKarti = 'genel'; aktifCiz(); }
                } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { dp.dvPlan = false; aktifCiz(); } })]));
        return kap;
    }
    // Duruşma / süre / karar formu Dava Takip sayfasında (dava.js); kaydedince pencere tazelenir.
    function dvForm(tur, kayit, k) {
        if (!window.__cuDavaFormu) { bildir('Dava formu bu sayfada açılamıyor.'); return; }
        window.__cuDavaFormu(k.id, tur, kayit || null, function() { seciliyiTazele(); dpIslerTazele(); });
    }
    function dvNedir(sayfa, s) {
        if (!d.dp.pdf) sayfa.appendChild(e('div', { sinif: 'dp-pdf' }, dpPdfDugmeleri(s, 'nedir')));
        const v = s.veri, k = v.kunye, dv = s.dava || {}, det = dv.detay, dk = dv.kunye || {}, dp = d.dp;
        const alindi = !!(det && det.alinma);
        const kisiler = (dp.isBen && dp.isBen.kisiler) || [];
        const sorumlu = e('select', { 'aria-label': 'Dosyanın sorumlusu', title: 'Duruşma ve süre önerileri sorumluya düşer' },
            [e('option', { value: '', metin: '— Sorumlu yok —' })].concat(kisiler.map(function(x) {
                return e('option', { value: String(x.id), metin: x.ad || x.hesap, selected: x.id === (dv.sorumlu_id != null ? dv.sorumlu_id : dk.sorumlu_id) });
            })));
        sorumlu.addEventListener('change', async function() {
            try { await istek('is/dava_sorumlu', { dosya: k.id, sorumlu_id: sorumlu.value ? Number(sorumlu.value) : null }); bildir('Sorumlu değişti; yeni öneriler ona düşer.', 'tamam'); seciliyiTazele(); }
            catch (x) { bildir(x.message, 'hata'); }
        });
        const bilgi = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'bilgi' }, [e('h3', { metin: 'Dosya bilgileri' }),
            dpSat('Mahkeme', k.birim), dpSat('Esas no', k.dosya_no), dpSat('Dosya türü', k.tur), k.yargi_turu ? dpSat('Yargı türü', k.yargi_turu) : null,
            det && det.dava_turleri ? dpSat('Dava türü', det.dava_turleri) : dk.konu ? dpSat('Dava türü', dk.konu) : null,
            det && det.acilis_turu ? dpSat('Açılış türü', det.acilis_turu) : null,
            dpSat('Açılış tarihi', k.acilis_tarihi ? gunMetni(k.acilis_tarihi) : ''), dpSat('UYAP\'ta', k.acik ? 'Açık' : (k.durum || 'Kapalı')),
            dpSat('Sıradaki duruşma', dvSonraki(dv)),
            det && det.basvuruya_birakilma ? dpSat('Başvuruya bırakılma', dvGun(det.basvuruya_birakilma)) : null,
            e('div', { sinif: 'sat' }, [e('span', { metin: 'Sorumlu' }), sorumlu]),
            dpSat('UYAP\'tan son alınma', det && det.alinma ? dvGun(det.alinma) : ''),
            dv.hata ? e('div', { sinif: 'dp-nf-hata', metin: 'Dava bilgisi okunamadı: ' + dv.hata }) : null,
            alindi ? null : e('div', { sinif: 'dp-not', metin: dvElle(k) ? 'Elle eklenen dosya: bilgiler elle girildi.' : 'Dava ayrıntısı (dava türü, açılış türü, ilgili dosyalar) henüz UYAP\'tan alınmadı.' }),
            alindi || dvElle(k) ? null : dvAlKutusu(k, true)]);
        const ilgiliSat = [['İlgili dosyalar', det && det.ilgili_dosyalar], ['İlgili davalar', det && det.ilgili_davalar], ['Seri davalar', det && det.ilgili_seri_davalar],
            ['Birleşen dosyalar', det && det.birlesen_dosyalar]].filter(function(x) { return x[1]; });
        const ilgili = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'ilgili' }, [e('h3', { metin: 'İlgili ve birleşen dosyalar' })]
            .concat(ilgiliSat.map(function(x) { return dpSat(x[0], x[1]); }))
            .concat(ilgiliSat.length ? [] : [e('div', { sinif: 'dp-not', metin: alindi ? 'UYAP\'ta ilgili ya da birleşen dosya yok.' : 'UYAP\'tan alınınca görünür.' })]));
        sayfa.appendChild(e('div', { sinif: 'dp-izgara' }, [bilgi, ilgili]));
        const satirlar = v.taraflar || [];
        const kap = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'taraflar' }, [e('h3', { metin: 'Dosya tarafları (' + satirlar.length + ')' })]);
        if (!satirlar.length) kap.appendChild(e('div', { sinif: 'dp-not', metin: 'Taraflar henüz UYAP\'tan alınmadı ("Dosyayı UYAP\'tan al").' }));
        else kap.appendChild(dpTablo('taraflar', [
            // Listede olmayan rol ("dahili davali", "fer'i mudahil") küçük harfle saklanır: baş harfler büyütülür.
            { ad: 'Rol', m: function(x) { return x.rol_etiket || String(x.rol || '').replace(/(^|\s)\S/g, function(h) { return h.toLocaleUpperCase('tr-TR'); }); } },
            { ad: 'Ad', m: function(x) { return x.ad; }, h: function(x) { return e('div', {}, [e('b', { metin: x.ad }), x.uyapta_gorulmedi ? e('div', { sinif: 'alt', metin: 'UYAP\'ta artık görünmüyor' }) : null]); } },
            { ad: 'Telefon', m: function(x) { return (x.telefonlar || []).map(function(t) { return t.metin + (t.aciklama ? ' ' + t.aciklama : ''); }).join(' '); },
              h: function(x) { return dpTelefonHucresi(x); } },
            { ad: 'Vekil', m: function(x) { return x.vekiller || ''; } }
        ], satirlar));
        sayfa.appendChild(kap);
        // Avukat (çok avukatlı büroda; tek avukatta bölüm boş kalır ve gizlenir): bağlı avukatlar ve imzalayan seçimi.
        const av = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'avukat', stil: 'display:none' });
        sayfa.appendChild(av);
        imzalayanCiz(av, k.id).then(function() { if (av.childNodes.length) av.style.display = ''; });
    }
    // Evrak türünden bölüm (evrak listesindeki UYAP tür adı; 15.12.2026 keşfi: zaptlar, dilekçeler, bilirkişi,
    // tebligatlar, harç / reddiyat). Bir evrak tek bölümde görünür, sıra önemli; hepsi "Belgeler"de de var.
    const DV_EVRAK_BOLUM = [
        ['zabit', /zapt|zab[ıi]t|tutanağ/i],
        ['bilirkisi', /bilirki[şs]i/i],
        ['karar', /karar|hüküm|ilam/i],
        ['teblig', /tebli[gğ]|mazbata|muht[ıi]ra/i],
        ['harc', /har[çc]|masraf|reddiyat|makbuz|dekont|vekalet pulu|tahsilat/i],
        ['dilekce', /dilek[çc]e|beyan|cevap|itiraz|talep|delil|tan[ıi]k|[ıi]slah|mazeret|vekaletname|bildir/i]
    ];
    function dvEvrakGrubu(x) {
        const t = (x.tur || '') + ' ' + (x.aciklama || '');
        for (let i = 0; i < DV_EVRAK_BOLUM.length; i++) if (DV_EVRAK_BOLUM[i][1].test(t)) return DV_EVRAK_BOLUM[i][0];
        return '';
    }
    function dvEvrakTablosu(ic, k, anahtar, l) {
        if (!l.length) { ic.appendChild(e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: 'Bu türde kayıtlı evrak yok.' })); return; }
        ic.appendChild(dpTablo(anahtar, [
            { ad: 'Tarih', m: function(x) { return x.tarih || ''; }, s: function(x) { return x.sira || ''; } },
            { ad: 'Yön', m: function(x) { return x.tip === 'GLN' ? 'Gelen' : x.tip === 'GDN' ? 'Giden' : ''; } },
            { ad: 'Tür', m: function(x) { return x.tur || ''; } },
            { ad: 'Açıklama', m: function(x) { return x.aciklama || ''; } },
            { ad: 'Gönderen', m: function(x) { return x.gonderen || ''; } },
            { ad: 'Büroda', m: function(x) { return x.kayitli ? 'Kayıtlı' : ''; } }], l,
            { tikla: function(x) { belgePencereAc(k.id, [{ ad: x.tur || 'Belge', istek: { evrak_no: x.no } }], 0, {}); },
              ipucu: 'Belgeyi aç (büroda kayıtlı değilse UYAP\'tan alınır)' }));
    }
    function dvOldu(sayfa, s) {
        const v = s.veri, k = v.kunye, dp = d.dp, dv = s.dava || {};
        const bolumler = [];
        const bolum = function(kod, ad, ozet, dikkat, ciz) { bolumler.push({ kod: kod, ad: ad, ozet: ozet, dikkat: dikkat, ciz: ciz }); };
        const yer = function(m) { return e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: m }); };
        const evr = dp.evraklar, evl = (evr && evr.evraklar) || [];
        // Türe göre bölümler yalnız dosyanın kendi evrakından; önceki / tevzi dosyalarınınki "Belgeler"de ayrı grupta.
        const grup = {}, digerN = evl.filter(function(x) { return x.diger_dosya; }).length;
        evl.forEach(function(x) { const g = !x.diger_dosya && dvEvrakGrubu(x); if (g) (grup[g] = grup[g] || []).push(x); });
        const n = function(g) { return (grup[g] || []).length; };
        const listeYok = evr && !evr.alim ? ' · evrak listesi alınmadı' : '';

        // 1. Duruşmalar ve zabıtlar.
        const dur = (dv.durusmalar || []).slice().sort(function(a, b) { return (b.tarih + (b.saat || '')).localeCompare(a.tarih + (a.saat || '')); });
        const sonraki = dvSonraki(dv);
        bolum('durusma', 'Duruşmalar ve zabıtlar', (dur.length ? dur.length + ' duruşma' : 'Duruşma kaydı yok') + (sonraki ? ' · sıradaki ' + sonraki : '') + (n('zabit') ? ' · ' + n('zabit') + ' zabıt' : ''),
            dur.some(function(x) { return x.uyap_gorunmuyor; }), function(ic) {
                if (dur.length) ic.appendChild(dpTablo('dv-durusma', [
                    { ad: 'Tarih', m: function(x) { return dvGun(x.tarih) + (x.saat ? ' ' + x.saat : ''); }, s: function(x) { return x.tarih + (x.saat || ''); } },
                    { ad: 'Tür', m: function(x) { return x.tur_etiket || ''; } },
                    { ad: 'Durum', m: function(x) { return (x.durum_etiket || '') + (x.uyap_gorunmuyor ? ' · UYAP listesinde yok' : ''); } },
                    { ad: 'UYAP sonucu', m: function(x) { return x.uyap_sonuc || ''; } },
                    { ad: 'Sonuç / ara karar', m: function(x) { return [x.sonuc, x.ara_karar ? 'Ara karar: ' + x.ara_karar : ''].filter(Boolean).join(' · '); } }], dur,
                    { tikla: function(x) { dvForm('durusma', x, k); }, ipucu: 'Duruşmayı düzenle (sonuç, ara karar)' }));
                else ic.appendChild(yer('Duruşma kaydı yok. Günlük duruşma listesi UYAP\'tan alınınca ya da "+ Duruşma" ile eklenir.'));
                ic.appendChild(e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d kucuk', type: 'button', metin: '+ Duruşma', onclick: function() { dvForm('durusma', null, k); } })]));
                ic.appendChild(e('h4', { metin: 'Zabıtlar' }));
                dvEvrakTablosu(ic, k, 'dv-zabit', grup.zabit || []);
            });
        // 2. Dilekçeler.
        const dil = grup.dilekce || [];
        const gelen = dil.filter(function(x) { return x.tip === 'GLN'; }).length, giden = dil.filter(function(x) { return x.tip === 'GDN'; }).length;
        bolum('dilekce', 'Dilekçeler', dil.length ? dil.length + ' evrak' + (gelen || giden ? ' (' + gelen + ' gelen, ' + giden + ' giden)' : '') : 'Kayıt yok' + listeYok, false,
            function(ic) { dvEvrakTablosu(ic, k, 'dv-dilekce', dil); });
        // 3. Bilirkişi.
        bolum('bilirkisi', 'Bilirkişi', n('bilirkisi') ? n('bilirkisi') + ' evrak · son ' + String(grup.bilirkisi[0].tarih || '').slice(0, 10) : 'Kayıt yok' + listeYok, false,
            function(ic) { dvEvrakTablosu(ic, k, 'dv-bilirkisi', grup.bilirkisi || []); });
        // 4. Tebligatlar ve muhtıralar.
        bolum('teblig', 'Tebligatlar ve muhtıralar', n('teblig') ? n('teblig') + ' evrak · son ' + String(grup.teblig[0].tarih || '').slice(0, 10) : 'Kayıt yok' + listeYok, false,
            function(ic) { dvEvrakTablosu(ic, k, 'dv-teblig', grup.teblig || []); });
        // 5. Harç, masraf, reddiyat.
        bolum('harc', 'Harç, masraf, reddiyat', n('harc') ? n('harc') + ' evrak' : 'Kayıt yok' + listeYok, false,
            function(ic) { dvEvrakTablosu(ic, k, 'dv-harc', grup.harc || []); });
        // 6. Kararlar ve kanun yolu (bizim kayıtlarımız + karar evrakı).
        const kar = dv.kararlar || [];
        bolum('karar', 'Kararlar ve kanun yolu', (kar.length ? kar.length + ' karar' : 'Karar kaydı yok') + (n('karar') ? ' · ' + n('karar') + ' evrak' : ''), false, function(ic) {
            if (kar.length) ic.appendChild(dpTablo('dv-karar', [
                { ad: 'Tarih', m: function(x) { return dvGun(x.karar_tarihi); }, s: function(x) { return x.karar_tarihi || ''; } },
                { ad: 'Tür', m: function(x) { return x.tur_etiket || x.tur || ''; } },
                { ad: 'Karar no', m: function(x) { return x.karar_no || ''; } },
                { ad: 'Özet', m: function(x) { return x.ozet || ''; } },
                { ad: 'Tebliğ', m: function(x) { return dvGun(x.teblig_tarihi); } },
                { ad: 'Kesinleşme', m: function(x) { return dvGun(x.kesinlesme_tarihi); } }], kar,
                { tikla: function(x) { dvForm('karar', x, k); }, ipucu: 'Kararı düzenle' }));
            else ic.appendChild(yer('Karar kaydı yok.'));
            ic.appendChild(e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d kucuk', type: 'button', metin: '+ Karar', onclick: function() { dvForm('karar', null, k); } })]));
            ic.appendChild(e('h4', { metin: 'Karar evrakı' }));
            dvEvrakTablosu(ic, k, 'dv-karar-evrak', grup.karar || []);
        });
        // 7. Safahat: harç / masraf hesaplama satırları varsayılan gizli (keşifte 80 satırın 34'ü).
        const mali = dp.mali, saf = mali && !mali.hata ? (mali.safahat || []) : [];
        const safAlindi = !!(mali && mali.alim && mali.alim.safahat);
        const gurultu = function(x) { return /hesapla/i.test(x.tur || ''); };
        const gizli = saf.filter(gurultu).length;
        bolum('safahat', 'Safahat', mali === null ? 'Okunuyor…' : !safAlindi ? 'UYAP\'tan alınmadı' : saf.length ? saf.length + ' kayıt · son ' + String(saf[0].gun || '').slice(0, 10) : 'Safahat yok', false, function(ic) {
            if (!safAlindi) { ic.appendChild(yer(mali && mali.hata ? 'Kayıtlı bilgi okunamadı: ' + mali.hata : 'Safahat UYAP\'tan henüz alınmadı ("Dosyayı UYAP\'tan al").')); return; }
            ic.appendChild(yer('UYAP\'tan alındı: ' + mali.alim.safahat + '.'));
            if (!saf.length) return;
            const l = dp.dvHarcGoster ? saf : saf.filter(function(x) { return !gurultu(x); });
            if (gizli) ic.appendChild(e('label', { sinif: 'dp-not', stil: 'display:flex;gap:6px;align-items:center;cursor:pointer' }, [
                e('input', { type: 'checkbox', checked: !!dp.dvHarcGoster, onchange: function(ev) { dp.dvHarcGoster = ev.target.checked; aktifCiz(); } }),
                'Harç / masraf hesaplama satırlarını da göster (' + gizli + ')']));
            ic.appendChild(dpTablo('dv-safahat', [
                { ad: 'Tarih', m: function(x) { return x.gun || ''; }, s: function(x) { return x.sira || x.gun || ''; } },
                { ad: 'İşlem yapan birim', m: function(x) { return x.birim || ''; } },
                { ad: 'Tür', m: function(x) { return x.tur || ''; } },
                { ad: 'Açıklama', m: function(x) { return x.aciklama || ''; } },
                { ad: 'Durum', m: function(x) { return x.statu || ''; } }], l));
        });
        // 8. Belgeler (bütün evrak; önceki / tevzi dosyalarınınki de).
        bolum('belgeler', 'Belgeler', evr === null || evr === undefined ? 'Okunuyor…' : evl.length
            ? evl.length + ' evrak' + (evl[0].tarih ? ' · son ' + String(evl[0].tarih).slice(0, 10) : '') + (evl.some(function(x) { return x.kayitli; }) ? ' · ' + evl.filter(function(x) { return x.kayitli; }).length + ' büroda' : '')
            + (digerN ? ' · ' + digerN + ' önceki / tevzi dosyasından' : '')
            : evr.alim ? 'Evrak yok' : 'Liste UYAP\'tan alınmadı', false, function(ic) { dpBelgelerBolumu(ic, k); });
        // 9. İletişim notları.
        const nt = dp.notlar;
        const ntOzet = nt === null ? 'Okunuyor…' : nt.hata ? 'Okunamadı' : nt.notlar.length ? nt.notlar.length + ' not · son ' + nt.notlar[0].zaman + (nt.notlar[0].gorusulen ? ' · ' + nt.notlar[0].gorusulen : '') : 'Not yok';
        bolum('notlar', 'İletişim notları', ntOzet, false, function(ic) { dpNotlarCiz(ic, v); });

        const acikMi = function(b) { return dp.pdf || (dp.acik[b.kod] != null ? dp.acik[b.kod] : b.dikkat); };
        sayfa.appendChild(e('div', { sinif: 'dp-atla' }, bolumler.map(function(b) {
            return e('button', { sinif: 'i-d kucuk', type: 'button', 'data-atla': b.kod, metin: b.ad, onclick: function() {
                const el = sayfa.querySelector('.dp-bolum[data-bolum="' + b.kod + '"]');
                if (!el) return;
                if (!el.open) el.open = true;
                el.scrollIntoView({ block: 'start' });
            } });
        }).concat(dp.pdf ? [] : [e('span', { sinif: 'dp-pdf-ara' })].concat(dpPdfDugmeleri(s, 'oldu')))));
        bolumler.forEach(function(b) {
            const ic = e('div', { sinif: 'dp-bolum-ic' });
            const el = e('details', { sinif: 'dp-bolum', 'data-bolum': b.kod, open: acikMi(b) }, [
                e('summary', {}, [e('span', { sinif: 'ad', metin: b.ad }), e('span', { sinif: 'ozet', metin: b.ozet }), b.dikkat ? dpHap('Dikkat', 'uyari') : null]), ic]);
            let cizildi = false;
            const ciz = function() { if (!cizildi && el.open) { cizildi = true; b.ciz(ic); } };
            el.addEventListener('toggle', function() { dp.acik[b.kod] = el.open; ciz(); });
            ciz();
            sayfa.appendChild(el);
        });
    }
    // Ne yapılacak: açık süreler, yaklaşan duruşmalar, bu dosyanın önerilen işleri, iş listesi.
    function dvYapilacak(sayfa, s) {
        const k = s.veri.kunye, dv = s.dava || {}, dp = d.dp, bugun = dpBugun();
        const kart = function(baslik, govde, dugmeler) {
            return e('section', { sinif: 'i-kart dp-kart' }, [e('h3', { metin: baslik })].concat(govde).concat(dugmeler ? [e('div', { sinif: 'i-eylem', stil: 'flex-wrap:wrap' }, dugmeler)] : []));
        };
        const kalan = function(iso) { return Math.round((new Date(iso + 'T00:00:00') - new Date(bugun + 'T00:00:00')) / 86400000); };
        const sureler = (dv.sureler || []).filter(function(x) { return x.durum === 'acik'; }).sort(function(a, b) { return String(a.son_gun).localeCompare(String(b.son_gun)); });
        sayfa.appendChild(kart('Açık süreler (' + sureler.length + ')', sureler.length ? [dpTablo('dv-sure', [
            { ad: 'Süre', m: function(x) { return x.ad || ''; } },
            { ad: 'Son gün', m: function(x) { return dvGun(x.son_gun); }, s: function(x) { return x.son_gun || ''; } },
            { ad: 'Kalan', m: function(x) { const n = kalan(x.son_gun); return n < 0 ? 'Geçti' : n === 0 ? 'Bugün' : n + ' gün'; }, s: function(x) { return kalan(x.son_gun); },
              h: function(x) { const n = kalan(x.son_gun); return dpHap(n < 0 ? 'Geçti' : n === 0 ? 'Bugün' : n + ' gün', n <= 2 ? 'kritik' : n <= 7 ? 'uyari' : 'notr'); } },
            { ad: 'Başlangıç', m: function(x) { return dvGun(x.baslangic); } },
            { ad: 'Not', m: function(x) { return x.aciklama || ''; } }], sureler, { tikla: function(x) { dvForm('sure', x, k); }, ipucu: 'Süreyi düzenle' })]
            : [e('div', { sinif: 'dp-not', metin: 'Açık süre yok.' })],
            [e('button', { sinif: 'i-d kucuk', type: 'button', metin: '+ Süre', onclick: function() { dvForm('sure', null, k); } })]));
        const yaklasan = (dv.durusmalar || []).filter(function(x) { return x.durum === 'bekliyor' && x.tarih >= bugun; })
            .sort(function(a, b) { return (a.tarih + (a.saat || '')).localeCompare(b.tarih + (b.saat || '')); });
        sayfa.appendChild(kart('Yaklaşan duruşmalar (' + yaklasan.length + ')', yaklasan.length ? [dpTablo('dv-yaklasan', [
            { ad: 'Tarih', m: function(x) { return dvGun(x.tarih) + (x.saat ? ' ' + x.saat : ''); }, s: function(x) { return x.tarih + (x.saat || ''); } },
            { ad: 'Tür', m: function(x) { return x.tur_etiket || ''; } },
            { ad: 'Kalan', m: function(x) { const n = kalan(x.tarih); return n === 0 ? 'Bugün' : n + ' gün'; }, s: function(x) { return kalan(x.tarih); } },
            { ad: 'Yer', m: function(x) { return x.yer || ''; } }], yaklasan, { tikla: function(x) { dvForm('durusma', x, k); }, ipucu: 'Duruşmayı düzenle' })]
            : [e('div', { sinif: 'dp-not', metin: 'Yaklaşan duruşma yok.' })],
            [e('button', { sinif: 'i-d kucuk', type: 'button', metin: '+ Duruşma', onclick: function() { dvForm('durusma', null, k); } }),
             e('button', { sinif: 'i-d kucuk', type: 'button', metin: '+ Karar', onclick: function() { dvForm('karar', null, k); } })]));
        // Bu dosyanın önerilen işleri (dava_veri öneriler; onaylayınca gerçek iş açılır).
        const on = dp.dvOneriler;
        if (on === undefined) {
            dp.dvOneriler = null;
            istek('is/dava_oneriler').then(function(l) { if (d.dp === dp) { dp.dvOneriler = (l || []).filter(function(x) { return x.dosya === k.id; }); aktifCiz(); } },
                function(x) { if (d.dp === dp) { dp.dvOneriler = { hata: x.message }; aktifCiz(); } });
        }
        const onl = Array.isArray(on) ? on : [];
        sayfa.appendChild(kart('Önerilen işler' + (Array.isArray(on) ? ' (' + onl.length + ')' : ''),
            on === null || on === undefined ? [e('div', { sinif: 'dp-not', metin: 'Okunuyor…' })]
            : on.hata ? [e('div', { sinif: 'dp-nf-hata', metin: 'Öneriler okunamadı: ' + on.hata })]
            : onl.length ? onl.map(function(x) {
                const yap = async function(onay, dugme) {
                    dugme.disabled = true;
                    try {
                        await istek(onay ? 'is/dava_oneri_onayla' : 'is/dava_oneri_reddet', { id: x.id });
                        bildir(onay ? 'İş açıldı: ' + x.baslik : 'Öneri reddedildi.', 'tamam');
                        dp.dvOneriler = undefined; dpIslerTazele(); aktifCiz();
                    } catch (er) { bildir(er.message, 'hata'); dugme.disabled = false; }
                };
                const onayla = e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Onayla, iş aç', onclick: function() { yap(true, onayla); } });
                const reddet = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Reddet', onclick: function() { yap(false, reddet); } });
                return e('div', { sinif: 'sat', stil: 'align-items:center;gap:8px' }, [
                    e('span', { metin: dvGun(x.son_tarih) + (x.son_saat ? ' ' + x.son_saat : '') }),
                    e('b', { stil: 'flex:1', title: x.aciklama || '', metin: x.baslik }), onayla, reddet]);
            }) : [e('div', { sinif: 'dp-not', metin: 'Bu dosya için bekleyen öneri yok. Duruşma ya da süre girilince sorumluya öneri düşer.' })]));
        sayfa.appendChild(kart('UYAP', [e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: 'Dava ayrıntısı, taraflar, safahat ve evrak listesi UYAP\'tan alınır; dosyaya hiçbir şey gönderilmez.' }),
            dvAlKutusu(k, false), ['talep', 'odeme', 'banka'].indexOf(dp.isKarti) < 0 ? dosyaIsKutusu(k.id) : null]));
        dpIsListesi(sayfa);
    }

    function dpCiz(s) {
        const v = s.veri, k = v.kunye, dp = d.dp;
        const dava = davaMi(k);
        const kok = e('div', { id: 'cu-dp', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Dosya penceresi: ' + k.dosya_no });
        kok.appendChild(e('div', { sinif: 'dp-bas' }, [
            e('div', { sinif: 'dp-baslik' }, [e('h2', { metin: k.dosya_no }), e('span', { sinif: 'alt', metin: k.birim + (k.tur ? ' · ' + k.tur : '') }),
                dpHap(k.acik ? 'UYAP: Açık' : 'UYAP: ' + (k.durum || 'Kapalı'), k.acik ? 'iyi' : 'notr'),
                dava ? dpHap(k.yargi_turu || 'Dava', 'bilgi') : dpHap('Büro: ' + k.islem_durumu_etiket, k.islem_durumu === 'aktif' ? 'iyi' : 'uyari')]),
            e('div', { sinif: 'dp-dugmeler' }, [
                dava ? e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Dosyayı UYAP\'tan al (' + DV_ISTEK + ' istek)', disabled: dosyaIsSuruyor(k.id) || dvElle(k),
                    title: dvElle(k) ? 'Elle eklenen dosya UYAP\'ta aranamaz' : 'Dava ayrıntısı, taraflar, safahat ve evrak listesi alınır (bulma 1, kapalıysa 1 daha + 4). Sorgu hakkı harcamaz, dosyaya hiçbir şey gönderilmez.',
                    onclick: async function() {
                        await dosyaGuncelle(k.id, { taraf: true, tebligat: false, safahat: true, belge: { liste: true } });
                        if (d.dp && d.dp.id === k.id) { d.dp.isKarti = 'genel'; aktifCiz(); }
                    } }) :
                e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Dosyayı UYAP\'tan al', disabled: dosyaIsSuruyor(k.id),
                    title: 'Bu dosyanın bilgilerini UYAP\'tan büroya alır. Önce neyin alınacağı sorulur: taraflar, tebligatlar ve PTT, kesinleşme, haciz durumu (işveren / banka cevapları), hesap ve tahsilatlar, safahat, evrak listesi ve belgeler. Kesinleştirme talebi için ayrıca onayınız istenir.',
                    onclick: async function() { if (await dosyaAlSor(k) && d.dp && d.dp.id === k.id) { d.dp.isKarti = 'genel'; aktifCiz(); } } }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'UYAP\'ta aç', title: 'Dosyayı UYAP\'ta bulup kartını açar', onclick: function() { uyaptaAc(k.uyap); } }),
                e('button', { sinif: 'i-d kucuk dp-kucult', type: 'button', metin: '–', title: 'Görev çubuğuna küçült (kaldığınız yer korunur)', 'aria-label': 'Küçült',
                    stil: 'min-width:32px;font-weight:700', onclick: dpKucult }),
                e('button', { sinif: 'i-d kucuk dp-kapat', type: 'button', metin: 'Kapat', title: 'Pencereyi kapat (Esc)', onclick: dpKapat })])
        ]));
        kok.appendChild(dpIsSeridi());
        if (dp.isKarti === 'genel' && d.dosyaIs && d.dosyaIs.dosya === k.id) kok.appendChild(e('div', { stil: 'padding:0 14px' }, [dosyaIsKutusu(k.id)]));
        kok.appendChild(e('div', { sinif: 'i-sekmeler dp-sekmeler', role: 'tablist' }, [['nedir', 'Nedir'], ['oldu', 'Ne oldu'], ['yapilacak', 'Ne yapılacak']].map(function(x) {
            return e('button', { sinif: dp.sekme === x[0] ? 'on' : '', type: 'button', role: 'tab', 'aria-selected': dp.sekme === x[0] ? 'true' : 'false', 'data-dp': x[0], metin: x[1],
                onclick: function() { dp.sekme = x[0]; dp.kaydir = 0; aktifCiz(); } });
        })));
        const ic = e('div', { sinif: 'dp-ic' });
        const sayfa = e('div', { sinif: 'dp-sayfa' });
        ic.appendChild(sayfa);
        ic.addEventListener('scroll', function() { dp.kaydir = ic.scrollTop; });
        kok.appendChild(ic);
        if (dava) { if (dp.sekme === 'nedir') dvNedir(sayfa, s); else if (dp.sekme === 'oldu') dvOldu(sayfa, s); else dvYapilacak(sayfa, s); }
        else if (dp.sekme === 'nedir') dpNedir(sayfa, s); else if (dp.sekme === 'oldu') dpOldu(sayfa, s); else dpYapilacak(sayfa, s);
        if (dp.kaydir) { const y = dp.kaydir; setTimeout(function() { ic.scrollTop = y; }, 0); }
        dpPencereCiz(kok);
        return kok;
    }

    // Taraf telefonları (12.12.2026; taraf_telefon.rs). Numara kişiye bağlıdır, kişinin bütün dosyalarında görünür. Yanlış
    // numara silinmez, "Ulaşılamıyor" diye işaretlenir (geri alınabilir). Görüşme notundaki numara kendiliğinden eklenir.
    function dpTelefonHucresi(x) {
        const dp = d.dp, l = x.telefonlar || [];
        const kap = e('div', { sinif: 'dp-tel' });
        l.forEach(function(t) {
            if (dp.telDuzenle === t.id) { kap.appendChild(dpTelDuzenFormu(t)); return; }
            const ipucu = (t.kaynak === 'gorusme' ? 'Görüşme notundan' : 'Elle') + ' eklendi' + (t.ekleyen ? ' · ' + t.ekleyen : '') + (t.eklendi ? ' · ' + t.eklendi : '')
                + (t.ulasilamiyor ? '\nUlaşılamıyor diye işaretlendi: ' + t.ulasilamiyor + (t.isaretleyen ? ' · ' + t.isaretleyen : '') : '');
            kap.appendChild(e('div', { sinif: 'dp-tel-sat' + (t.ulasilamiyor ? ' kapali' : ''), title: ipucu }, [
                e('span', { sinif: 'dp-tel-no', metin: t.metin }),
                t.aciklama ? e('span', { sinif: 'alt', metin: t.aciklama }) : null,
                t.ulasilamiyor ? e('span', { sinif: 'dp-tel-hap', metin: 'Ulaşılamıyor' }) : null,
                // Düğme durum etiketi gibi okunmasın (kullanıcı 14.12.2026): işaret düğmesi ne yaptığını söyler.
                e('button', { type: 'button', sinif: 'dp-tel-is', metin: 'Düzenle', 'aria-label': t.metin + ': numarayı ya da açıklamayı düzenle',
                    onclick: function() { dp.telDuzenle = t.id; dp.telEkle = null; aktifCiz(); } }),
                e('button', { type: 'button', sinif: 'dp-tel-is', metin: t.ulasilamiyor ? 'İşareti kaldır' : 'Ulaşılamıyor diye işaretle',
                    'aria-label': t.metin + (t.ulasilamiyor ? ': ulaşılamıyor işaretini kaldır' : ': ulaşılamıyor diye işaretle'),
                    onclick: async function() {
                        try { await istek('taraf_telefon_durum', { id: t.id, ulasilamiyor: !t.ulasilamiyor }); seciliyiTazele(); }
                        catch (er) { bildir(er.message, 'hata'); }
                    } })]));
        });
        if (dp.telEkle !== x.bag) {
            kap.appendChild(e('div', {}, [e('button', { type: 'button', sinif: 'dp-tel-is', metin: 'Numara ekle', 'aria-label': x.ad + ': numara ekle',
                onclick: function() { dp.telEkle = x.bag; aktifCiz(); } })]));
            return kap;
        }
        const no = e('input', { type: 'tel', placeholder: '0532 123 45 67', maxlength: 25, 'aria-label': 'Telefon numarası' });
        const ac = e('input', { type: 'text', placeholder: 'Açıklama (cep, iş…)', maxlength: 100, 'aria-label': 'Açıklama' });
        const kaydet = async function() {
            if (!no.value.trim()) { no.focus(); return; }
            try {
                const r = await istek('taraf_telefon', { bag: x.bag, numara: no.value, aciklama: ac.value });
                dp.telEkle = null;
                bildir(r && r.yeni === false ? 'Bu numara zaten kayıtlı.' : 'Numara kaydedildi.', 'tamam');
                seciliyiTazele();
            } catch (er) { bildir(er.message, 'hata'); no.focus(); }
        };
        const enter = function(ev) { if (ev.key === 'Enter') { ev.preventDefault(); kaydet(); } else if (ev.key === 'Escape') { ev.stopPropagation(); dp.telEkle = null; aktifCiz(); } };
        no.addEventListener('keydown', enter);
        ac.addEventListener('keydown', enter);
        kap.appendChild(e('div', { sinif: 'dp-tel-form' }, [no, ac,
            e('button', { type: 'button', sinif: 'i-d kucuk ana', metin: 'Kaydet', onclick: kaydet }),
            e('button', { type: 'button', sinif: 'i-d kucuk', metin: 'Vazgeç', onclick: function() { dp.telEkle = null; aktifCiz(); } })]));
        setTimeout(function() { if (document.activeElement === document.body || !document.activeElement) no.focus(); }, 0);
        return kap;
    }

    // Kayıtlı numarayı ve açıklamasını düzeltme formu (taraf_telefon_duzenle).
    function dpTelDuzenFormu(t) {
        const dp = d.dp;
        const no = e('input', { type: 'tel', value: t.metin, maxlength: 25, 'aria-label': 'Telefon numarası' });
        const ac = e('input', { type: 'text', value: t.aciklama || '', placeholder: 'Açıklama (cep, iş…)', maxlength: 100, 'aria-label': 'Açıklama' });
        const kaydet = async function() {
            if (!no.value.trim()) { no.focus(); return; }
            try {
                await istek('taraf_telefon_duzenle', { id: t.id, numara: no.value, aciklama: ac.value });
                dp.telDuzenle = null;
                bildir('Numara güncellendi.', 'tamam');
                seciliyiTazele();
            } catch (er) { bildir(er.message, 'hata'); no.focus(); }
        };
        const enter = function(ev) { if (ev.key === 'Enter') { ev.preventDefault(); kaydet(); } else if (ev.key === 'Escape') { ev.stopPropagation(); dp.telDuzenle = null; aktifCiz(); } };
        no.addEventListener('keydown', enter);
        ac.addEventListener('keydown', enter);
        setTimeout(function() { no.focus(); }, 0);
        return e('div', { sinif: 'dp-tel-form' }, [no, ac,
            e('button', { type: 'button', sinif: 'i-d kucuk ana', metin: 'Kaydet', onclick: kaydet }),
            e('button', { type: 'button', sinif: 'i-d kucuk', metin: 'Vazgeç', onclick: function() { dp.telDuzenle = null; aktifCiz(); } })]);
    }

    // Nedir: dosya bilgileri, dosya hesabı, taraflar (borçlunun büro durumu, kesinleşmesi, adresleri).
    function dpNedir(sayfa, s) {
        if (!d.dp.pdf) sayfa.appendChild(e('div', { sinif: 'dp-pdf' }, dpPdfDugmeleri(s, 'nedir')));
        const v = s.veri, k = v.kunye, t = v.takip, sg = s.sorgu;
        const takipAdi = function(ad, kod) { return ad || (kod ? 'Kod ' + kod + ' (adı alınmadı)' : ''); };
        const durumSec = e('select', { 'aria-label': 'Dosyanın büro durumu' }, [['aktif', 'Aktif - işlem yapılabilir'], ['pasif', 'Pasif - işlem yapma'], ['beklemede', 'Beklemede']].map(function(o) {
            const op = e('option', { value: o[0], metin: o[1] }); if (k.islem_durumu === o[0]) op.selected = true; return op;
        }));
        durumSec.addEventListener('change', async function() {
            try { await istek('islem_durumu', { dosya: k.id, durum: durumSec.value, notu: k.islem_durumu_notu || '', bekleme_bitis: k.bekleme_bitis || null }); bildir('Dosyanın durumu kaydedildi.'); seciliyiTazele(); }
            catch (x) { bildir(x.message, 'hata'); durumSec.value = k.islem_durumu; }
        });
        const kesinlesme = k.talimat ? 'Talimat dosyası: kesinleşme yok' : t.kesinlesme_yok ? t.kesinlesme_yok
            : t.kesinlesme_suresi_gun ? t.kesinlesme_suresi_gun + ' gün' + (t.kural ? ' (' + t.kural + ')' : '') : 'Tanımlı değil';
        const bilgi = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'bilgi' }, [e('h3', { metin: 'Dosya bilgileri' }),
            dpSat('Birim', k.birim), dpSat('Dosya no', k.dosya_no), dpSat('Dosya türü', k.tur), k.yargi_turu ? dpSat('Yargı türü', k.yargi_turu) : null,
            dpSat('Açılış tarihi', k.acilis_tarihi ? gunMetni(k.acilis_tarihi) : ''), dpSat('UYAP\'ta', k.acik ? 'Açık' : (k.durum || 'Kapalı')),
            t.okundu ? dpSat('Takip türü', takipAdi(t.turu_ad, t.turu)) : null, t.okundu ? dpSat('Takip yolu', takipAdi(t.yolu_ad, t.yolu)) : null,
            t.okundu ? dpSat('Takip şekli', takipAdi(t.sekli_ad, t.sekli) + (t.ornek_no ? ' (Örnek ' + t.ornek_no + ')' : '')) : null,
            t.okundu ? null : e('div', { sinif: 'dp-not', metin: 'Takip türü, yolu ve şekli henüz UYAP\'tan alınmadı ("Dosyayı UYAP\'tan al").' }),
            dpSat('Kesinleşme süresi', kesinlesme),
            k.talimat || t.kesinlesme_yok ? null : dpSat('İtiraz', (t.itiraz_gun ? t.itiraz_gun + ' gün, ' : '') + (t.itiraz_durdurur === false ? 'takibi durdurmaz' : 'takibi durdurur')),
            k.mts_kaynakli ? dpSat('MTS', 'MTS\'den geldi: kesinleşme MTS ödeme emrine göre') : null,
            e('div', { sinif: 'sat' }, [e('span', { metin: 'Büro durumu' }), durumSec]),
            k.islem_durumu_notu ? dpSat('Durum notu', k.islem_durumu_notu) : null,
            dpSat('UYAP\'tan son alınma', k.son_guncelleme)]);
        const mali = d.dp.mali, kalemler = (mali && mali.hesap) || [];
        const hesap = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'hesap' }, [e('h3', { metin: 'Dosya hesabı' })]);
        if (mali && mali.alim && mali.alim.hesap) {
            // UYAP'ın Dosya Hesabı: grup 1 alacak kalemleri, 2 yatan para, 3 bakiye (UYAP'taki sırayla).
            kalemler.forEach(function(x, i) {
                const sat = dpSat(x.ad, x.tutar == null ? '' : dpPara(x.tutar), x.tutar == null ? 'UYAP bu kalemde tutar vermedi' : '');
                if (i > 0 && kalemler[i - 1].grup !== x.grup) sat.classList.add('dp-hesap-ayrac');
                if (x.grup === 3) sat.classList.add('dp-hesap-bakiye');
                hesap.appendChild(sat);
            });
            if (!kalemler.length) hesap.appendChild(e('div', { sinif: 'dp-not', metin: 'UYAP bu dosya için hesap kalemi vermedi.' }));
            hesap.appendChild(dpSat('UYAP\'tan alındı', mali.alim.hesap));
        } else {
            hesap.appendChild(dpSat('Alacak toplamı (takipte)', dpPara(t.alacak_toplam)));
            hesap.appendChild(dpSat('Vekâlet ücreti', dpPara(t.vekalet_ucreti)));
            hesap.appendChild(dpSat('Tahsil harcı', dpPara(t.tahsil_harci)));
            hesap.appendChild(e('div', { sinif: 'dp-not', metin: mali === null ? 'Kayıtlı hesap okunuyor…' : mali.hata ? 'Kayıtlı hesap okunamadı: ' + mali.hata
                : 'UYAP\'ın Dosya Hesabı (güncel borç, faiz, yatan para, bakiye) henüz alınmadı. Yukarıdakiler takip açılışındaki tutarlar.' }));
        }
        hesap.appendChild(dpMaliDugmesi(k, !(mali && mali.alim && mali.alim.hesap)));
        if (d.dosyaIs && d.dosyaIs.dosya === k.id) hesap.appendChild(dosyaIsKutusu(k.id));
        hesap.appendChild(e('div', { sinif: 'dp-not', metin: 'Alacak kalemleri ileride eklenecek.' }));
        sayfa.appendChild(e('div', { sinif: 'dp-izgara' }, [bilgi, hesap]));

        // Taraflar.
        const sgBorclu = function(bag) { return ((sg && sg.borclular) || []).find(function(x) { return x.bag === bag; }); };
        const satirlar = v.taraflar.map(function(x) { return Object.assign({ _sg: x.rol === 'borclu' ? sgBorclu(x.bag) : null }, x); });
        const adresMetni = function(x) {
            const l = [];
            const ms = x._sg && x._sg.son && x._sg.son.mernis;
            if (ms && ms.adres) l.push(['Mernis sorgusu (' + ms.zaman + ')', ms.adres]);
            if (x.mernis && x.mernis.adres && !(ms && ms.adres === x.mernis.adres)) l.push(['Mernis (' + x.mernis.zaman + ')', x.mernis.adres]);
            if (x.mernis && x.mernis.teblig_adresi) l.push(['Tebligat adresi', x.mernis.teblig_adresi]);
            return l;
        };
        const kap = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'taraflar' }, [e('h3', { metin: 'Dosya tarafları (' + satirlar.length + ')' })]);
        if (!satirlar.length) kap.appendChild(e('div', { sinif: 'dp-not', metin: k.acik ? 'Taraflar henüz UYAP\'tan alınmadı ("Dosyayı UYAP\'tan al").' : 'Kapalı dosya: taraflar alınmadı. Gerekirse "Dosyayı UYAP\'tan al" ile alınır.' }));
        else kap.appendChild(dpTablo('taraflar', [
            { ad: 'Rol', m: function(x) { return x.rol_etiket; } },
            { ad: 'Ad', m: function(x) { return x.ad; }, h: function(x) { return e('div', {}, [e('b', { metin: x.ad }), x.uyapta_gorulmedi ? e('div', { sinif: 'alt', metin: 'UYAP\'ta artık görünmüyor' }) : null]); } },
            { ad: 'Telefon', m: function(x) { return (x.telefonlar || []).map(function(t) { return t.metin + (t.aciklama ? ' ' + t.aciklama : ''); }).join(' '); },
              h: function(x) { return dpTelefonHucresi(x); } },
            { ad: 'Kimlik', m: function(x) { return x.kimlik || ''; } },
            { ad: 'Vekil', m: function(x) { return x.vekiller || ''; } },
            { ad: 'Büro durumu', m: function(x) { return x._sg ? ({ aktif: 'Aktif', pasif: 'Pasif', beklemede: 'Beklemede' }[x._sg.islem_durumu] || x._sg.islem_durumu) : ''; },
              h: function(x) {
                  if (!x._sg) return null;
                  const sec = e('select', { 'aria-label': x.ad + ': büro durumu', title: 'Pasif ya da beklemedeki borçlu sorguya ve haciz işlemlerine katılmaz' },
                      [['aktif', 'Aktif'], ['pasif', 'Pasif'], ['beklemede', 'Beklemede']].map(function(o) { const op = e('option', { value: o[0], metin: o[1] }); if (x._sg.islem_durumu === o[0]) op.selected = true; return op; }));
                  sec.addEventListener('change', async function() {
                      try { await istek('borclu_islem_durumu', { bag: x.bag, durum: sec.value }); bildir('Borçlunun durumu kaydedildi.'); seciliyiTazele(); }
                      catch (er) { bildir(er.message); sec.value = x._sg.islem_durumu; }
                  });
                  return sec;
              } },
            { ad: 'Kesinleşme', m: function(x) { return x.rol === 'borclu' ? (x.kesinlesme || x.asama_metni || '') : ''; } },
            { ad: 'Tebligat', m: function(x) { return x.rol === 'borclu' ? (x.tebligat || '') : ''; } },
            { ad: 'Adres', m: function(x) { return adresMetni(x).map(function(a) { return a[1]; }).join(' '); },
              h: function(x) {
                  const l = adresMetni(x);
                  if (!l.length) return null;
                  const farkli = l.length > 1 && l.some(function(a) { return a[1] !== l[0][1]; });
                  return e('div', { sinif: 'dp-adres' }, l.map(function(a) { return e('div', {}, [e('span', { sinif: 'alt', metin: a[0] + ': ' }), a[1]]); })
                      .concat(farkli ? [e('div', { sinif: 'dp-farkli', metin: 'Adresler farklı' })] : []));
              } }
        ], satirlar));
        sayfa.appendChild(kap);
    }

    // Ne oldu: alt alta açılır bölümler; kapalıyken özet satırı. Dikkat isteyen bölüm açık gelir.
    const DP_SORGU_ADI = { banka: 'Banka', arac: 'Araç', tapu: 'Tapu', sgk: 'SGK', sgk_haciz: 'SGK haciz', posta_ceki: 'Posta çeki', firma: 'Firma', mernis: 'Mernis adresi', icra_dosyasi: 'İcra dosyası' };
    const DP_BAG_DURUM = { bekliyor: 'Onay bekliyor', otomatik: 'Geçerli (kendiliğinden)', onaylandi: 'Geçerli (onaylı)', reddedildi: 'Reddedildi' };
    // SGK sorgusunun ayrıntısı (sorgu_sgk.rs `sgk_sonuclari`): her borçlunun son SGK sorgusunda her alt sorgu ayrı tablo
    // (kaynaklar arası tutarsızlıkta veriler birleştirilmez). Kayıt çıkmayan alt sorgu tek satır.
    function dpSgkAyrinti(ic, sg) {
        const yer = function(m) { return e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: m }); };
        const bir = function(l, ayrac) { return l.filter(function(x) { return x != null && x !== ''; }).join(ayrac || ' · '); };
        const tl = function(x) { return x == null ? '' : Number(x).toLocaleString('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' TL'; };
        const satirlar = function(l) { return e('div', {}, l.filter(function(x) { return x && x[1]; }).map(function(x) { return e('div', {}, [x[0] ? e('span', { sinif: 'alt', metin: x[0] + ' ' }) : null, x[1]]); })); };
        const kalin = function(a, alt) { return e('div', {}, [e('b', { metin: a || '—' }), alt ? e('div', { sinif: 'alt', metin: alt }) : null]); };
        const yon = function(y) { return bir([y.ad + (y.gorev ? ' (' + y.gorev + ')' : ''), y.tckn ? 'TCKN ' + y.tckn : '', y.dogum_tarihi ? 'd. ' + y.dogum_tarihi + (y.dogum_yeri ? ' ' + y.dogum_yeri : '') : '']); };
        const SUTUN = {
            ssk_calisan: [
                { ad: 'İş yeri', m: function(k) { return bir([k.isyeri, k.adres]); }, h: function(k) { return kalin(k.isyeri, k.adres); } },
                { ad: 'Kimlik', m: function(k) { return bir([k.vergi, k.isveren_kimlik, k.isyeri_sicil]); },
                    h: function(k) { return satirlar([['VKN', k.vergi], ['TCKN', k.isveren_kimlik], ['İş yeri sicil', k.isyeri_sicil]]); } },
                { ad: 'Giriş / çıkış', m: function(k) { return bir([k.son_giris, k.cikis]); }, s: function(k) { return dpGunSayi(k.son_giris); },
                    h: function(k) { return satirlar([['İlk işe giriş', k.ilk_giris], ['Son giriş', k.son_giris], ['Çıkış', k.cikis || 'yok']]); } },
                { ad: 'Dönem', m: function(k) { return k.donem; } },
                { ad: 'Aracı', m: function(k) { return k.araci; } },
                { ad: 'Asıl işveren', m: function(k) { return bir([k.asil_isveren, k.asil_vergi]); },
                    h: function(k) { return k.asil_isveren || k.asil_vergi ? satirlar([['', k.asil_isveren], ['VKN', k.asil_vergi], ['Sicil', k.asil_sicil], ['Adres', k.asil_adres]]) : null; } },
                { ad: 'Sigorta sicil', m: function(k) { return k.sicil; } }],
            kamu_calisan: [
                { ad: 'Kurum', m: function(k) { return k.kurum; }, h: function(k) { return kalin(k.kurum, bir([k.kurum_il, k.kurum_ilce], ' / ')); } },
                { ad: 'Unvan', m: function(k) { return k.unvan; } },
                { ad: 'Başlama', m: function(k) { return k.son_giris || ''; }, s: function(k) { return dpGunSayi(k.son_giris); } },
                { ad: 'Durum', m: function(k) { return bir([k.durum_kapsami, k.durum_aciklamasi]); } }],
            emekli: [
                { ad: 'Aylık türü', m: function(k) { return bir([k.aylik_turu, k.durum]); }, h: function(k) { return kalin(k.aylik_turu, k.durum); } },
                { ad: 'Başlangıç', m: function(k) { return k.baslangic || ''; }, s: function(k) { return dpGunSayi(k.baslangic); } },
                { ad: 'Tutarlar', m: function(k) { return tl(k.toplam != null ? k.toplam : k.aylik); }, s: function(k) { return k.toplam != null ? k.toplam : (k.aylik || 0); },
                    h: function(k) { return satirlar([['Aylık', tl(k.aylik)], ['Brüt', tl(k.brut)], ['Ek ödeme', tl(k.ek_odeme)], ['Sağlık kesintisi', tl(k.saglik_kesintisi)], ['Kesinti', tl(k.kesinti)], ['Toplam', tl(k.toplam)]]); } },
                { ad: 'Banka', m: function(k) { return bir([k.banka, k.sube, k.banka_il]); }, h: function(k) { return k.banka ? kalin(k.banka, bir([k.sube, k.banka_il])) : null; } },
                { ad: 'Dönem', m: function(k) { return bir([k.donem, k.odeme_donemi, k.periyot]); },
                    h: function(k) { return satirlar([['Dönem', k.donem], ['Ödeme dönemi', k.odeme_donemi], ['Periyot', k.periyot]]); } },
                { ad: 'Pay', m: function(k) { return k.pay ? k.pay + '/' + k.payda : ''; } },
                { ad: 'Kimlik', m: function(k) { return bir([k.sicil, k.tahsis]); },
                    h: function(k) { return satirlar([['Sicil', k.sicil], ['Tahsis', k.tahsis], ['Tahsis ili', k.tahsis_il], ['Katsayı', k.katsayi]]); } },
                { ad: 'Kişi', m: function(k) { return bir([k.yakinlik, k.unvan, k.derece_kademe]); },
                    h: function(k) { return satirlar([['Yakınlık', k.yakinlik], ['Unvan', k.unvan], ['Derece / kademe', k.derece_kademe]]); } }],
            bagkur_calisan: [
                { ad: 'Bağkur no', m: function(k) { return k.bag_no; } },
                { ad: 'Tescil', m: function(k) { return k.tescil || ''; }, s: function(k) { return dpGunSayi(k.tescil); } },
                { ad: 'Terk', m: function(k) { return k.terk ? bir([k.terk, k.terk_aciklama]) : 'terk yok'; }, s: function(k) { return dpGunSayi(k.terk); } },
                { ad: 'Meslek il / ilçe', m: function(k) { return bir([k.il, k.ilce], ' / '); } }],
            isyeri: [
                { ad: 'İş yeri', m: function(k) { return bir([k.unvan, k.mahiyet]); }, h: function(k) { return kalin(k.unvan, k.mahiyet); } },
                { ad: 'Adres', m: function(k) { return k.adres; } },
                { ad: 'Sıra no / şube', m: function(k) { return bir([k.sira_no, k.il, k.eski_sube, k.yeni_sube]); },
                    h: function(k) { return satirlar([['Sıra no', k.sira_no], ['İl kodu', k.il], ['Eski şube', k.eski_sube], ['Yeni şube', k.yeni_sube]]); } },
                { ad: 'Yöneticiler', m: function(k) { return (k.yoneticiler || []).map(yon).join(' ; '); }, s: function(k) { return (k.yoneticiler || []).length; },
                    h: function(k) { return (k.yoneticiler || []).length ? e('div', {}, k.yoneticiler.map(function(y) { return e('div', { metin: yon(y) }); })) : null; } }],
            yetkili: [
                { ad: 'Ad', m: function(y) { return y.ad; } }, { ad: 'Görev', m: function(y) { return y.gorev; } },
                { ad: 'TCKN', m: function(y) { return y.tckn; } }, { ad: 'Uyruk', m: function(y) { return y.uyruk; } },
                { ad: 'Baba / ana', m: function(y) { return bir([y.baba, y.ana], ' / '); } }, { ad: 'Cinsiyet', m: function(y) { return y.cinsiyet; } },
                { ad: 'Doğum', m: function(y) { return bir([y.dogum_tarihi, y.dogum_yeri]); }, s: function(y) { return dpGunSayi(y.dogum_tarihi); } },
                { ad: 'Referans', m: function(y) { return y.referans; } }]
        };
        const borclular = ((sg && sg.borclular) || []).filter(function(b) { return b.son && b.son.sgk; });
        if (!borclular.length) return;
        borclular.forEach(function(b) {
            const son = b.son.sgk, altlar = son.altlar || [];
            const varSay = altlar.filter(function(a) { return a.durum === 'var'; }).length;
            const kap = e('details', { sinif: 'dp-sgk', 'data-sgk': String(b.bag), open: d.dp.pdf || d.dp.acik['sgk-' + b.bag] !== false }, [
                e('summary', {}, [e('b', { metin: 'SGK ayrıntısı · ' + b.ad }), e('span', { sinif: 'alt', metin: ' · ' + son.zaman + ' · ' + varSay + ' / ' + altlar.length + ' alt sorguda kayıt' })])]);
            kap.addEventListener('toggle', function() { d.dp.acik['sgk-' + b.bag] = kap.open; });
            altlar.forEach(function(a) {
                const kayitlar = a.kayitlar || [], yetkililer = a.yetkililer || [];
                if (a.durum !== 'var' || (!kayitlar.length && !yetkililer.length)) {
                    kap.appendChild(e('div', { sinif: 'dp-sgk-alt' }, [e('b', { metin: a.ad + ': ' }), e('span', { sinif: 'dp-not', stil: 'margin:0',
                        metin: a.durum === 'var' ? 'kayıt var' : a.durum === 'yok' ? (a.mesaj || 'kayıt yok') : (SORGU_DURUM[a.durum] || a.durum) + (a.mesaj ? ' — ' + a.mesaj : '') })]));
                    return;
                }
                kap.appendChild(e('div', { sinif: 'dp-alt-baslik dp-sgk-baslik', metin: a.ad + ' (' + kayitlar.length + ' kayıt)' + (a.sorgu_tarihi ? ' · SGK sorgu tarihi ' + a.sorgu_tarihi : '') }));
                const sutun = SUTUN[/emekli/.test(a.alt) ? 'emekli' : a.alt];
                if (sutun && kayitlar.length) kap.appendChild(dpTablo('sgk-' + b.bag + '-' + a.alt, sutun, kayitlar));
                if (yetkililer.length) {
                    kap.appendChild(e('div', { sinif: 'dp-alt-baslik dp-sgk-baslik', metin: 'İş yeri yetkilileri (' + yetkililer.length + ')' }));
                    kap.appendChild(dpTablo('sgk-' + b.bag + '-yetkili', SUTUN.yetkili, yetkililer));
                }
            });
            ic.appendChild(kap);
        });
    }
    // Son sorgular (borçlu × tür) ve olumlu sonuçta haciz talebi durumu; Ne oldu → Sorgu sonuçları ile Ne yapılacak aynı
    // hesabı kullanır (01.12.2026).
    function dpSorguSatirlari(s) {
        const sg = s.sorgu, hz = s.haciz;
        const sorgular = [];
        ((sg && sg.borclular) || []).forEach(function(b) {
            Object.keys(b.son || {}).forEach(function(tur) {
                const son = b.son[tur];
                const adet = tur === 'banka' ? (son.bankalar || []).length + ' banka' : tur === 'arac' ? (son.araclar || []).length + ' araç'
                    : tur === 'tapu' ? (son.tasinmazlar || []).length + ' taşınmaz'
                    : tur === 'sgk' ? (son.altlar || []).filter(function(a) { return a.durum === 'var'; }).length + ' / ' + (son.altlar || []).length + ' alt sorguda kayıt'
                    : tur === 'firma' ? (son.sirketler || []).length + ' şirket' : tur === 'mernis' ? (son.adres || 'adres yok')
                    : tur === 'icra_dosyasi' ? (son.dosyalar || []).length + ' dosya'
                    : tur === 'posta_ceki' ? (son.hesaplar || []).filter(function(h) { return !h.bos; }).length + ' hesap' : (son.kayitlar || []).length + ' kayıt türü';
                const ayrinti = tur === 'banka' ? (son.bankalar || []).map(function(x) { return x.ad; }).join(', ') : '';
                const satir = { borclu: b.ad, bag: b.bag, tur: DP_SORGU_ADI[tur] || tur, zaman: son.zaman, sonuc: son.durum === 'var' ? adet : (SORGU_DURUM[son.durum] || son.durum) + (son.hata ? ': ' + son.hata : ''), ayrinti: ayrinti };
                // Olumlu sonuçta haciz talebi gönderildi mi (haciz adımlarından; dosya düzeyinde) ve sıradaki haciz adımı.
                const kalem = son.durum === 'var' && /^[1-9]/.test(adet) ? dpHacizKalemi(tur, son) : null;
                if (kalem) {
                    const kamu = !!(b.son.sgk && (b.son.sgk.altlar || []).some(function(a) { return a.alt === 'kamu_calisan' && a.durum === 'var'; }));
                    satir.kalem = kalem;
                    satir.talep = dpHacizTalebi(kalem, dpIsoYap(son.zaman), hz);
                    satir.adimlar = dpHacizAdimlari(kalem, satir.talep, kamu);
                    // Alacak / araç / taşınmaz / SGK programdan gönderildiyse (evrak listesi henüz alınmamış olabilir).
                    if (!satir.talep.gonderildi && (kalem === 'alacak' || DP_VARLIK[kalem])) {
                        const anah = dpKalemAnahtarlari(kalem, son);
                        const giden = anah.map(function(a) { return dpProgramKaydi(son, a); }).filter(dpProgramGitti);
                        if (anah.length && giden.length === anah.length) {
                            const gun = giden.map(function(g) { return g.gun; }).sort().pop();
                            satir.talep = { gonderildi: true, z: null, program: true, metin: 'Programdan gönderildi ' + gunMetni(gun) };
                            satir.adimlar = [{ anahtar: 'h-hz-tensip' }];
                        } else if (giden.length) satir.talep.metin = giden.length + ' / ' + anah.length + ' kayda programdan gönderildi';
                    }
                    // Haczimiz sürüyorsa yeniden talep önerilmez (maaş işveren başına ayrıca hesaplanır).
                    if (!satir.talep.gonderildi && kalem !== 'maas') {
                        const zs = dpSurenZincirler(kalem, hz);
                        const surenAdim = function(metin) {
                            satir.talep = { gonderildi: true, z: zs[0] || null, suren: true, metin: metin };
                            satir.adimlar = zs[0] ? dpHacizAdimlari(kalem, satir.talep, kamu) : [];
                        };
                        if (kalem === 'arac' || kalem === 'tasinmaz') {
                            const c = DP_VARLIK[kalem], l = c.liste(son);
                            const konular = zs.map(function(z) { return (z.konular || []).join(' '); }).join(' ');
                            const konuDuz = dpVarlikAnahtar(konular);
                            const kapsanan = l.filter(function(x) {
                                if (!c.secili(x) || dpProgramGitti(dpProgramKaydi(son, c.anahtar(x)))) return true;
                                const p = kalem === 'arac' ? dpVarlikAnahtar(x.plaka || '') : '';
                                return !!p && p.indexOf('*') < 0 && konuDuz.indexOf(p) >= 0;
                            });
                            if (l.length && kapsanan.length === l.length) surenAdim('Haczimiz var (' + l.length + ' ' + c.ad + ')');
                            else if (kapsanan.length) satir.talep.metin = kapsanan.length + ' / ' + l.length + ' ' + c.ad + ' üzerinde haczimiz var; kalanlara gönderilmedi';
                        } else if (kalem === 'banka') {
                            const bd = dpBankaDurumlari(s, b.bag);
                            if (bd && bd.bankalar.length && bd.bankalar.every(function(k) { return k.durum !== 'gitmedi'; })) surenAdim('Bankalara haciz gitmiş');
                        } else if (zs.length) surenAdim('Haczimiz sürüyor: talep ' + zs[0].talep_gunu + (zs[0].grup_etiket ? ' · ' + zs[0].grup_etiket : ''));
                    }
                    if (kalem === 'maas') {
                        // İşveren başına: güncel işverenler (yoksa hepsi); talep "gönderildi" ancak hepsine gittiyse.
                        const isv = maasIsverenleri(s.maas).filter(function(x) { return x.bag === b.bag; });
                        const gun = isv.filter(function(x) { return x.guncel; });
                        satir.isverenler = gun.length ? gun : isv;
                        if (satir.isverenler.length) {
                            const giden = satir.isverenler.filter(function(x) { return x.durum === 'gonderildi'; }).length;
                            satir.talep = { gonderildi: giden === satir.isverenler.length, z: null,
                                metin: satir.isverenler.length === 1 ? (giden ? 'Gönderildi' + (satir.isverenler[0].zincir && satir.isverenler[0].zincir.talep ? ' ' + satir.isverenler[0].zincir.talep : '') : satir.isverenler[0].durum === 'belirsiz' ? 'Belirsiz' : 'Gönderilmedi')
                                    : giden + ' / ' + satir.isverenler.length + ' işverene gönderildi' };
                        }
                    }
                }
                sorgular.push(satir);
            });
        });
        return sorgular;
    }
    function dpOldu(sayfa, s) {
        const v = s.veri, k = v.kunye, dp = d.dp, sg = s.sorgu, hz = s.haciz;
        const bolumler = [];
        const bolum = function(kod, ad, ozet, dikkat, ciz) { bolumler.push({ kod: kod, ad: ad, ozet: ozet, dikkat: dikkat, ciz: ciz }); };
        const borclular = v.taraflar.filter(function(x) { return x.rol === 'borclu' && !x.uyapta_gorulmedi; });
        const yer = function(m) { return e('div', { sinif: 'dp-not', stil: 'margin-top:0', metin: m }); };

        // 1. Kesinleşme.
        const kesin = borclular.filter(function(x) { return x.asama === 'kesinlesti' || x.kesinlesme_durumu === 'kesinlesti'; }).length;
        bolum('kesin', 'Kesinleşme', k.talimat ? 'Talimat dosyası: kesinleşme yok' : borclular.length ? borclular.length + ' borçludan ' + kesin + '\'i kesinleşti' : 'Borçlu kaydı yok',
            !k.talimat && borclular.length > 0 && kesin < borclular.length, function(ic) {
                if (!borclular.length) { ic.appendChild(yer('Taraflar henüz UYAP\'tan alınmadı.')); return; }
                const tekB = borclular.length === 1;
                const kesIsleri = function(x) { return dpAcikIsler().filter(function(t) { return (t.konu === 'kesinlesme' || (!t.konu && DP_KES_ADIM.indexOf(dpIsAnahtari(t)) >= 0)) && dpBorcluIsi(t, x, tekB); }); };
                ic.appendChild(dpTablo('kesin', [
                    { ad: 'Borçlu', m: function(x) { return x.ad; } },
                    { ad: 'Aşama', m: function(x) { return x.asama_metni || ''; } },
                    { ad: 'Kesinleşme', m: function(x) { return x.kesinlesme || ''; } },
                    { ad: 'Tebligat', m: function(x) { return x.tebligat || ''; } },
                    { ad: 'İtiraz', m: function(x) { return x.itiraz ? 'Var' + (x.itiraz_tarihi ? ' (' + gunMetni(x.itiraz_tarihi) + ')' : '') : ''; } },
                    { ad: 'Sıradaki adım ve iş', m: function(x) { return kesIsleri(x).map(function(t) { return t.baslik; }).join(', '); },
                      h: function(x) {
                          const adimlar = dpKesAdimlari(x, k), isler = kesIsleri(x);
                          if (!adimlar.length && !isler.length) return null;
                          return dpAdimHucresi(isler, adimlar, { konu: 'kesinlesme', taraf_id: x.bag, taraf_adi: x.ad }, adimlar.length ? dpKontrolDugmesi(k, adimlar[0].anahtar === 'h-kes-tarih') : null, DP_KES_ADIM);
                      } }
                ], borclular));
                ic.appendChild(yer('Adım, borçlunun aşamasından: tebligat oluşturulmadı → PTT\'ye verilmedi → tebliğe çıktı → tebliğ / iade (mazbata) → kesinleşme günü. "Kontrol et" tebligatları UYAP\'tan alır; aşama ilerleyince açık işi tamamlayıp sıradakini açın.')).classList.add('dp-ipucu');
            });

        // 2. Tebligatlar.
        const teb = v.tebligatlar || [];
        bolum('teb', 'Tebligatlar', teb.length ? teb.length + ' tebligat' + ((v.alinamayan || []).length ? ' · ' + v.alinamayan.length + ' alınamadı' : '') + (teb[0] && teb[0].evrak_tarihi ? ' · son ' + teb[0].evrak_tarihi : '') : 'Tebligat kaydı yok',
            false, function(ic) {
                if (!teb.length) { ic.appendChild(yer('Tebligat kaydı yok. "Yalnız tebligatları al" ile alınır.')); return; }
                ic.appendChild(dpTablo('teb', [
                    { ad: 'Evrak tarihi', m: function(x) { return x.evrak_tarihi || ''; }, s: function(x) { return dpGunSayi(x.evrak_tarihi); } },
                    { ad: 'Tür', m: function(x) { return x.tur || ''; } },
                    // Muhatap: tebligatın kime çıktığı (evrak açıklamasındaki "[3. Taraf AKBANK …]"); İlgilisi: hangi
                    // borçlu için (1.12.2026; eskiden muhatap yerine hep borçlu yazıyordu).
                    { ad: 'Muhatap', m: function(x) { return x.muhatap || x.borclu || ''; } },
                    { ad: 'İlgilisi', m: function(x) { return x.borclu || ''; } },
                    { ad: 'Barkod', m: function(x) { return x.barkod || (x.elektronik ? 'e-Tebligat' : ''); } },
                    { ad: 'Durum', m: function(x) { return x.mazbata || x.ptt_durumu || x.teslim_sekli || ''; } },
                    { ad: 'Son işlem', m: function(x) { return x.son_islem_tarihi || ''; }, s: function(x) { return dpGunSayi(x.son_islem_tarihi); } },
                    // Mazbata ↔ tebligat elle bağı (1.12.2026; eski paneldeki sağ tık menüsünün aynısı, düğmeyle).
                    { ad: 'Mazbata', m: function(x) { return x.mazbata_var ? 'Döndü' + (x.mazbata_elle ? ' (elle bağlı)' : '') : x.elektronik ? 'Gerekmez' : 'Dönmedi'; },
                      h: function(x) {
                          const durum = x.mazbata_var ? 'Döndü' + (x.mazbata_elle ? ' (elle bağlı)' : '') : x.elektronik ? 'Gerekmez (e-tebligat)' : 'Dönmedi';
                          if (x.elektronik) return e('span', { sinif: 'silik', metin: durum });
                          return e('div', { sinif: 'dp-mz' }, [e('span', { metin: durum }), e('button', { sinif: 'i-d kucuk', type: 'button', metin: x.mazbata_elle ? 'Bağı değiştir ▾' : 'Mazbata bağla ▾',
                              title: 'Dosyadaki mazbata evraklarından birini bu tebligata bağlar (mazbata tebligattan önce dönemez)',
                              onclick: function(ev) { ev.stopPropagation(); tebligatMazbataMenusu(ev, k.id, x, v.mazbatalar || []); } })]);
                      } }
                ], teb));
                // Mazbata evrakları: hangi tebligata bağlı; fotoğraf olarak taranan (barkodsuz) mazbata elle bağlanır.
                const mzl = v.mazbatalar || [], fiziki = teb.filter(function(x) { return !x.elektronik; });
                if (mzl.length) {
                    ic.appendChild(e('div', { sinif: 'dp-alt-baslik', stil: 'margin-top:12px', metin: 'Mazbata evrakları (' + mzl.length + ')' }));
                    ic.appendChild(dpTablo('mazbata', [
                        { ad: 'Evrak tarihi', m: function(m) { return m.evrak_tarihi || ''; }, s: function(m) { return dpGunSayi(m.evrak_tarihi); } },
                        { ad: 'Tür', m: function(m) { return m.tur || ''; } },
                        { ad: 'Açıklama', m: function(m) { return m.aciklama || ''; } },
                        { ad: 'Bağlı olduğu tebligat', m: function(m) {
                            const t = m.elle_tebligat ? teb.find(function(x) { return x.evrak_no === m.elle_tebligat; }) : null;
                            return m.elle_tebligat ? (t ? tebligatEtiketi(t) : 'evrak ' + m.elle_tebligat) + (m.iade ? ' · iade döndü' : m.teblig_tarihi ? ' · tebliğ ' + m.teblig_tarihi : '') : 'Elle bağ yok (program eşleştirir)';
                        } },
                        { ad: '', m: function() { return ''; }, h: function(m) {
                            return e('button', { sinif: 'i-d kucuk', type: 'button', metin: m.elle_tebligat ? 'Bağı değiştir ▾' : 'Tebligata bağla ▾',
                                title: 'Bu mazbatayı bir PTT tebligatına bağlar; önerilen ★ ile işaretli',
                                onclick: function(ev) { ev.stopPropagation(); mazbataTebligatMenusu(ev, k.id, m, fiziki); } });
                        } }
                    ], mzl));
                    ic.appendChild(yer('Bağlayınca tebliğ ve kesinleşme yeniden hesaplanır. PTT\'de tebliğ günü olmayan tebligatta mazbatanın sonucu (tebliğ tarihi ya da iade) sorulur.'));
                }
            });

        // 3. Sorgu sonuçları (son sorgu, borçlu × tür). Araç ve taşınmaz ayrıntısı Haciz bölümünde.
        const sorgular = dpSorguSatirlari(s);
        const tekBorclu = ((sg && sg.borclular) || []).length === 1;
        sorgular.forEach(function(r) {
            r.tekBorclu = tekBorclu;
            r.kalemSayisi = sorgular.filter(function(x) { return x.kalem && x.bag === r.bag; }).length;
        });
        const olumlu = sorgular.filter(function(r) { return r.kalem; });
        const talepli = olumlu.filter(function(r) { return r.talep.gonderildi; }).length;
        const sonSorgu = sorgular.map(function(x) { return x.zaman; }).sort(function(a, b) { return dpGunSayi(b) - dpGunSayi(a); })[0];
        bolum('sorgu', 'Sorgu sonuçları', sorgular.length ? sorgular.length + ' sorgu sonucu · son ' + sonSorgu
                + (olumlu.length ? ' · haciz talebi ' + (talepli === olumlu.length ? 'hepsine gönderildi' : talepli + ' / ' + olumlu.length + ' olumlu sonuçta gönderildi') : '') : 'Sorgu yapılmamış',
            olumlu.length > talepli, function(ic) {
            if (!sorgular.length) { ic.appendChild(yer('Bu dosyanın borçluları sorgulanmamış. Sorgu, kartın Borçlular sekmesinden ya da Sorgu sekmesinden yapılır.')); return; }
            const bankaPlani = dpBankaPlani(s);
            if (bankaPlani) ic.appendChild(bankaPlani);
            ic.appendChild(dpTablo('sorgu', [
                { ad: 'Borçlu', m: function(x) { return x.borclu; } },
                { ad: 'Sorgu', m: function(x) { return x.tur; } },
                { ad: 'Zaman', m: function(x) { return x.zaman || ''; }, s: function(x) { return dpGunSayi(x.zaman); } },
                { ad: 'Sonuç', m: function(x) { return x.sonuc; } },
                { ad: 'Ayrıntı', m: function(x) { return x.ayrinti; } },
                { ad: 'Haciz talebi', m: function(x) { return x.talep ? x.talep.metin : ''; },
                  h: function(x) { return x.talep ? dpHap(x.talep.metin, x.talep.gonderildi ? 'iyi' : 'uyari') : null; } },
                { ad: 'Haciz adımı ve iş', m: function(x) { return x.kalem ? DP_KALEM_ADI[x.kalem] || x.kalem : ''; }, h: function(x) { return x.kalem ? dpHacizHucresi(x, k, hz) : null; } }
            ], sorgular));
            ic.appendChild(yer('Haciz talebi bilgisi evrak listesinden okunan haciz adımlarındandır ve dosya düzeyindedir (talepte borçlu ayrımı yok). Tebligat adımları banka, özel işveren maaşı, araç ve taşınmaz (103 davetiyesi) için; kamu işverene yazı KEP ile gider, posta çekinde tebligat yoktur. Araç ve taşınmazların haciz durumu Haciz bölümünde.'));
            // Sorgu sonuçlarının tamamı (Sorgu sekmesindeki borçlu panelinin aynısı; 1.12.2026): bankalar, araçlar ve
            // mahrumiyetler, taşınmazlar, SGK alt sorguları, şirketler ve rolleri, posta çeki hesapları, alacaklı olduğu dosyalar.
            v.taraflar.filter(function(x) { return x.rol === 'borclu'; }).forEach(function(b) {
                const sb = sorguBolumu(v, b, 'sonuc');
                if (!sb) return;
                ic.appendChild(e('div', { sinif: 'dp-sorgu-sonuc' }, [
                    e('div', { sinif: 'dp-alt-baslik' }, [b.ad, b.kimlik ? e('span', { sinif: 'alt', metin: ' · ' + b.kimlik }) : null]), sb]));
            });
            if (ic.querySelector('details.cu-katla')) ic.insertBefore(katlaHepsi(ic), ic.querySelector('.dp-sorgu-sonuc'));
            dpSgkAyrinti(ic, sg);
        });

        // 4. Haciz (kartın Haciz sekmesiyle aynı çizim).
        const varliklar = (hz && hz.varliklar) || [], zincirler = (hz && hz.zincirler) || [];
        const oteki = zincirler.filter(function(z) { return !(z.varliklar || []).length; });
        const say = function(g) { return varliklar.filter(function(x) { return x.durum && x.durum.grup === g; }).length; };
        const hzOzet = [];
        if (varliklar.length) hzOzet.push(varliklar.length + ' araç / taşınmaz' + (say('var') ? ' · ' + say('var') + ' hacizli' : '') + (say('uzere') ? ' · ' + say('uzere') + ' düşmek üzere' : '') + (say('dustu') ? ' · ' + say('dustu') + ' düşmüş' : ''));
        if (oteki.length) hzOzet.push(oteki.length + ' öteki haciz adımı');
        const mIsv = maasIsverenleri(s.maas), mGitmedi = mIsv.filter(function(x) { return x.guncel && (x.durum === 'gonderilmedi' || x.durum === 'yeniden'); }).length;
        if (mIsv.length) hzOzet.push(mIsv.length + ' işveren' + (mGitmedi ? ' (' + mGitmedi + '\'ine maaş haczi gitmemiş)' : ''));
        bolum('haciz', 'Haciz', hzOzet.join(' · ') || 'Haciz adımı ve sorguda araç / taşınmaz yok', say('uzere') + say('dustu') + mGitmedi > 0, function(ic) {
            if (!hz) { ic.appendChild(yer('Haciz bilgisi okunamadı.')); return; }
            hacizAdimlariCiz(ic, hz, s.maas, true);
        });

        // 5–7. Tahsilat ve ödemeler (UYAP'ın Tahsilat / Reddiyat bilgisi; icra_mali.rs). Kayıtlıysa gösterilir; yoksa düğme.
        const mali = dp.mali, alindi = !!(mali && mali.alim && mali.alim.tahsilat);
        const tahs = alindi ? (mali.tahsilat || []).filter(function(x) { return x.sinif === 'borc'; }) : [];
        const masraf = alindi ? (mali.tahsilat || []).filter(function(x) { return x.sinif !== 'borc'; }) : [];
        const redd = alindi ? (mali.reddiyat || []) : [];
        const topla = function(l, a) { return l.reduce(function(t, x) { return t + (Number(x[a]) || 0); }, 0); };
        const maliOzet = function(l, ad, alan) {
            if (mali === null) return 'Okunuyor…';
            if (!alindi) return 'UYAP\'tan alınmadı';
            return l.length ? l.length + ' ' + ad + ' · toplam ' + dpPara(topla(l, alan)) + (l[0].gun ? ' · son ' + String(l[0].gun).slice(0, 10) : '') : ad + ' yok (alındı ' + mali.alim.tahsilat + ')';
        };
        const alinmadiYaz = function(ic, ne) {
            ic.appendChild(yer(mali && mali.hata ? 'Kayıtlı bilgi okunamadı: ' + mali.hata : ne + ' UYAP\'tan henüz alınmadı.'));
            ic.appendChild(dpMaliDugmesi(k, true));
        };
        const alimNotu = function(ic) {
            const tp = mali.alim.toplamlar || {};
            const l = [['Toplam tahsilat', tp.toplamTahsilat], ['Toplam reddiyat', tp.toplamreddiyat], ['Haricen', tp.haricen], ['Tahsil harcı', tp.toplamTahsilHarci], ['Kalan', tp.toplamKalan]]
                .filter(function(x) { return x[1] != null && x[1] !== ''; }).map(function(x) { return x[0] + ' ' + dpPara(x[1]); });
            ic.appendChild(yer('UYAP\'tan alındı: ' + mali.alim.tahsilat + (l.length ? ' · UYAP toplamları: ' + l.join(' · ') : '')));
        };
        const sTarih = { ad: 'Tarih', m: function(x) { return x.gun || ''; }, s: function(x) { return x.sira || ''; } };
        const sMakbuz = { ad: 'Makbuz', m: function(x) { return x.makbuz || ''; } };
        bolum('tahsilat', 'Tahsilatlar', maliOzet(tahs, 'tahsilat', 'tutar'), false, function(ic) {
            if (!alindi) { alinmadiYaz(ic, 'Borç tahsilatları'); return; }
            alimNotu(ic);
            if (!tahs.length) { ic.appendChild(yer('UYAP\'ta borç tahsilatı yok.')); return; }
            ic.appendChild(dpTablo('tahsilat', [sTarih,
                { ad: 'Tür', m: function(x) { return x.tahsilat_turu || ''; } },
                { ad: 'Tutar', m: function(x) { return dpPara(x.tutar); }, s: function(x) { return x.tutar; } },
                { ad: 'Tahsil harcı', m: function(x) { return x.tahsil_harci == null ? '' : dpPara(x.tahsil_harci); }, s: function(x) { return x.tahsil_harci || 0; } },
                { ad: 'Kalan', m: function(x) { return dpPara(x.kalan); }, s: function(x) { return x.kalan; } },
                { ad: 'Ödeyen', m: function(x) { return x.odeyen || ''; } }, sMakbuz], tahs));
        });
        bolum('odeme_gelen', 'Dosyaya yapılan ödemeler', maliOzet(masraf, 'ödeme', 'tutar'), false, function(ic) {
            if (!alindi) { alinmadiYaz(ic, 'Masraf, harç ve avans ödemeleri'); return; }
            if (!masraf.length) { ic.appendChild(yer('UYAP\'ta harç / masraf ödemesi yok.')); return; }
            ic.appendChild(dpTablo('odeme_gelen', [sTarih,
                { ad: 'Liste', m: function(x) { return x.tur === 'harc' ? 'Harç / masraf' : 'Tahsilat'; } },
                { ad: 'Ad', m: function(x) { return x.tahsilat_turu || ''; } },
                { ad: 'Tutar', m: function(x) { return dpPara(x.tutar); }, s: function(x) { return x.tutar; } },
                { ad: 'Ödeyen', m: function(x) { return x.odeyen || ''; } }, sMakbuz], masraf));
        });
        bolum('odeme_giden', 'Dosyadan yapılan ödemeler', maliOzet(redd, 'reddiyat', 'odenecek'), false, function(ic) {
            if (!alindi) { alinmadiYaz(ic, 'Reddiyatlar (alacaklıya, vekile, iade)'); return; }
            if (!redd.length) { ic.appendChild(yer('UYAP\'ta reddiyat yok.')); return; }
            ic.appendChild(dpTablo('odeme_giden', [sTarih,
                { ad: 'Neden', m: function(x) { return x.neden || ''; } },
                { ad: 'Kişi', m: function(x) { return x.kisi || ''; } },
                { ad: 'Miktar', m: function(x) { return dpPara(x.miktar); }, s: function(x) { return x.miktar; } },
                { ad: 'Ödenecek', m: function(x) { return dpPara(x.odenecek); }, s: function(x) { return x.odenecek; } },
                { ad: 'Durum', m: function(x) { return x.durum || ''; } }, sMakbuz], redd));
        });

        // Safahat (01.12.2026): UYAP dosya penceresinin Safahat sekmesi; yalnız düğmeyle alınır (2 istek), saklanır.
        const saf = mali && !mali.hata ? (mali.safahat || []) : [];
        const safAlindi = !!(mali && mali.alim && mali.alim.safahat);
        bolum('safahat', 'Safahat', mali === null ? 'Okunuyor…' : !safAlindi ? 'UYAP\'tan alınmadı'
            : saf.length ? saf.length + ' kayıt · son ' + String(saf[0].gun || '').slice(0, 10) : 'Safahat yok (alındı ' + mali.alim.safahat + ')', false, function(ic) {
            if (!safAlindi) {
                ic.appendChild(yer(mali && mali.hata ? 'Kayıtlı bilgi okunamadı: ' + mali.hata : 'Safahat UYAP\'tan henüz alınmadı.'));
                ic.appendChild(dpSafahatDugmesi(k, true));
                return;
            }
            ic.appendChild(e('div', { sinif: 'dp-mali-not' }, [yer('UYAP\'tan alındı: ' + mali.alim.safahat + '.'), dpSafahatDugmesi(k, false)]));
            if (!saf.length) { ic.appendChild(yer('UYAP\'ta safahat kaydı yok.')); return; }
            ic.appendChild(dpTablo('safahat', [sTarih,
                { ad: 'İşlem yapan birim', m: function(x) { return x.birim || ''; } },
                { ad: 'Tür', m: function(x) { return x.tur || ''; } },
                { ad: 'Açıklama', m: function(x) { return x.aciklama || ''; } },
                { ad: 'Durum', m: function(x) { return x.statu || ''; } }], saf));
        });

        // Belgeler (02.12.2026): kayıtlı evrak listesi; satıra tıklayınca belge penceresi.
        const evr = dp.evraklar, evl = (evr && evr.evraklar) || [];
        bolum('belgeler', 'Belgeler', evr === null || evr === undefined ? 'Okunuyor…' : evl.length
            ? evl.length + ' evrak' + (evl[0].tarih ? ' · son ' + String(evl[0].tarih).slice(0, 10) : '') + (evl.some(function(x) { return x.kayitli; }) ? ' · ' + evl.filter(function(x) { return x.kayitli; }).length + ' büroda' : '')
            : evr.alim ? 'Evrak yok' : 'Liste UYAP\'tan alınmadı', false, function(ic) { dpBelgelerBolumu(ic, k); });

        // 8. İlişkili dosyalar: dosya bağları (talimat, diğer haciz, rehin, iflas) + borçlunun alacaklı olduğu dosyalar.
        const bg = dp.baglar;
        const baglar = ((bg && bg.satirlar) || []).map(function(g) {
            const bu = g.ana.id === k.id, karsi = bu ? g.bagli : g.ana;
            return { tur: BAG_TUR[g.tur] || g.tur, yon: bu ? 'Bağlı dosya' : 'Ana dosya', dosya: karsi.birim + ' ' + karsi.dosya_no, acik: karsi.acik ? 'Açık' : 'Kapalı',
                     durum: DP_BAG_DURUM[g.durum] || g.durum, borclu: g.borclu || '' };
        });
        const alacakli = [];
        ((sg && sg.borclular) || []).forEach(function(b) {
            (b.alacakli_dosyalar || []).forEach(function(f) { alacakli.push({ borclu: b.ad, dosya: f.birim + ' ' + f.dosya_no, tur: f.tur || '', durum: f.durum || '', acilis: f.acilis || '' }); });
        });
        bolum('iliskili', 'İlişkili dosyalar', bg === null ? 'Okunuyor…' : (baglar.length || alacakli.length) ? [baglar.length ? baglar.length + ' bağlı icra dosyası' : '', alacakli.length ? 'borçlunun alacaklı olduğu ' + alacakli.length + ' dosya' : ''].filter(Boolean).join(' · ') : 'İlişkili dosya yok',
            baglar.some(function(x) { return x.durum === DP_BAG_DURUM.bekliyor; }), function(ic) {
                if (bg && bg.hata) ic.appendChild(yer('Dosya bağları okunamadı: ' + bg.hata));
                ic.appendChild(e('div', { sinif: 'dp-alt-baslik', metin: 'Bağlı icra dosyaları' }));
                if (baglar.length) ic.appendChild(dpTablo('bag', [
                    { ad: 'Bağ', m: function(x) { return x.tur; } }, { ad: 'Bu dosyaya göre', m: function(x) { return x.yon; } },
                    { ad: 'Dosya', m: function(x) { return x.dosya; } }, { ad: 'UYAP\'ta', m: function(x) { return x.acik; } },
                    { ad: 'Bağ durumu', m: function(x) { return x.durum; } }, { ad: 'Borçlu', m: function(x) { return x.borclu; } }
                ], baglar));
                else ic.appendChild(yer(bg === null ? 'Okunuyor…' : 'Kayıtlı bağ yok (Dosya Bağları sekmesi).'));
                ic.appendChild(e('div', { sinif: 'dp-alt-baslik', stil: 'margin-top:12px', metin: 'Borçlunun alacaklı olduğu dosyalar (İcra dosyası sorgusundan)' }));
                if (alacakli.length) ic.appendChild(dpTablo('alacakli', [
                    { ad: 'Borçlu', m: function(x) { return x.borclu; } }, { ad: 'Dosya', m: function(x) { return x.dosya; } },
                    { ad: 'Tür', m: function(x) { return x.tur; } }, { ad: 'Durum', m: function(x) { return x.durum; } },
                    { ad: 'Açılış', m: function(x) { return x.acilis; }, s: function(x) { return dpGunSayi(x.acilis); } }
                ], alacakli));
                else ic.appendChild(yer('Kayıt yok.'));
                ic.appendChild(yer('Dava dosyaları ileride eklenecek.'));
            });

        // 9. Dosya geçmişi (programın gördüğü durum değişiklikleri).
        const g = s.gecmis || [];
        bolum('gecmis', 'Dosya geçmişi', g.length ? g.length + ' olay' + (g[0] && g[0].zaman ? ' · son ' + gunMetni(g[0].zaman) : '') : 'Kayıtlı olay yok', false, function(ic) { gecmisCiz(ic, g); });

        // 10. İletişim notları (3. aşama; eski adı "Görüşme ve dosya notları").
        const nt = dp.notlar;
        const ntOzet = nt === null ? 'Okunuyor…' : nt.hata ? 'Okunamadı' : nt.notlar.length ? nt.notlar.length + ' not · son ' + nt.notlar[0].zaman + (nt.notlar[0].gorusulen ? ' · ' + nt.notlar[0].gorusulen : '') : 'Not yok';
        bolum('notlar', 'İletişim notları', ntOzet, false, function(ic) { dpNotlarCiz(ic, v); });

        // Atlama çubuğu ve bölümler.
        const acikMi = function(b) { return dp.pdf || (dp.acik[b.kod] != null ? dp.acik[b.kod] : b.dikkat); };
        sayfa.appendChild(e('div', { sinif: 'dp-atla' }, bolumler.map(function(b) {
            return e('button', { sinif: 'i-d kucuk', type: 'button', 'data-atla': b.kod, metin: b.ad, onclick: function() {
                const el = sayfa.querySelector('.dp-bolum[data-bolum="' + b.kod + '"]');
                if (!el) return;
                if (!el.open) el.open = true;
                el.scrollIntoView({ block: 'start' });
            } });
        }).concat(dp.pdf ? [] : [e('span', { sinif: 'dp-pdf-ara' })].concat(dpPdfDugmeleri(s, 'oldu')))));
        bolumler.forEach(function(b) {
            const ic = e('div', { sinif: 'dp-bolum-ic' });
            const el = e('details', { sinif: 'dp-bolum', 'data-bolum': b.kod, open: acikMi(b) }, [
                e('summary', {}, [e('span', { sinif: 'ad', metin: b.ad }), e('span', { sinif: 'ozet', metin: b.ozet }), b.dikkat ? dpHap('Dikkat', 'uyari') : null]), ic]);
            let cizildi = false;
            const ciz = function() { if (!cizildi && el.open) { cizildi = true; b.ciz(ic); } };
            el.addEventListener('toggle', function() { dp.acik[b.kod] = el.open; ciz(); });
            ciz();
            sayfa.appendChild(el);
        });
    }

    // ── Banka haczi (01.12.2026; banka_haczi_gonder.rs) ──
    // Banka adı anahtarı: icra_haciz_varlik::banka_anahtari'nin aynısı (tür / ülke sözcükleri atılır; "ziraat", "garanti").
    const DP_BANKA_AT = ['t', 'tc', 'tas', 'tao', 'as', 'turkiye', 'turk', 'cumhuriyeti', 'anonim', 'sirketi', 'ortakligi', 'genel', 'mudurlugu', 'bankasi', 'bank', 'banka', 'sb'];
    function dpBankaAnahtari(ad) {
        const s = String(ad || '').replace(/İ/g, 'i').replace(/I/g, 'ı').toLowerCase()
            .replace(/ç/g, 'c').replace(/ğ/g, 'g').replace(/ı/g, 'i').replace(/ö/g, 'o').replace(/ş/g, 's').replace(/ü/g, 'u').replace(/â/g, 'a').replace(/î/g, 'i').replace(/û/g, 'u');
        const k = s.split(/\s+/).map(function(w) { return w.replace(/[^a-z0-9]/g, ''); }).filter(function(w) { return w && DP_BANKA_AT.indexOf(w) < 0; }).join(' ');
        return k === 'qnb finansbank' || k === 'finansbank' ? 'qnb' : k;
    }
    // Borçlunun son banka sorgusundaki her bankanın haciz durumu. gitmedi: talep gönderilebilir; gitti: sorgudan sonra bu
    // bankaya haciz talebi / ihbarname var (haciz adımlarından ya da programdan); belirsiz: sorgudan sonra banka talebi var
    // ama hangi bankalara gittiği okunmamış; listede_yok: UYAP'ın banka haczi listesinde yok (gönderilemez).
    function dpBankaDurumlari(s, bag) {
        const b = ((s.sorgu && s.sorgu.borclular) || []).find(function(x) { return x.bag === bag; });
        const son = b && b.son && b.son.banka;
        if (!son || son.durum !== 'var') return null;
        const sorguIso = dpIsoYap(son.zaman);
        const zincirler = ((s.haciz && s.haciz.zincirler) || []).filter(function(z) { return z.tur === 'banka' && z.talep_iso && (!sorguIso || z.talep_iso >= sorguIso || DP_HZ_SUREN[z.grup]); });
        const bilinen = {};
        zincirler.forEach(function(z) {
            (z.konular || []).concat((z.tebligatlar || []).map(function(t) { return t.muhatap; })).forEach(function(a) { if (a) bilinen[dpBankaAnahtari(a)] = z.talep_gunu; });
        });
        const icerikli = zincirler.some(function(z) { return (z.konular || []).length || (z.tebligatlar || []).length; });
        const bankalar = (son.bankalar || []).map(function(k) {
            const anahtar = k.anahtar || dpBankaAnahtari(k.ad);
            let durum = 'gitmedi', metin = 'Haciz gitmemiş';
            if (k.program && k.program.sonuc === 'gonderildi' && (!sorguIso || k.program.gun >= sorguIso)) { durum = 'gitti'; metin = 'Programdan gönderildi ' + gunMetni(k.program.gun); }
            else if (bilinen[anahtar]) { durum = 'gitti'; metin = 'Haciz talebi ' + bilinen[anahtar]; }
            else if (zincirler.length && !icerikli) { durum = 'belirsiz'; metin = 'Sorgudan sonra banka haczi talebi var; hangi bankalara gittiği okunmadı'; }
            // Banka adın anahtarıyla seçilir; sunucu onu UYAP'ın banka haczi listesindeki adla eşler (02.12.2026).
            if (!anahtar) { durum = 'listede_yok'; metin = 'Banka adı tanınmadı: UYAP üzerinden gönderilemez'; }
            return { ad: k.ad, anahtar: anahtar, durum: durum, metin: metin, program: k.program };
        });
        return { sorgu: son.zaman, bankalar: bankalar, borclu: b.ad, bag: bag };
    }
    function dpBankaPlaniAc(bag) {
        const dp = d.dp;
        if (!dp) return;
        dp.bankaPlan = { bag: bag, secim: null };
        dpBolumeGit('sorgu');
    }
    // Plan kutusu: haciz gitmemiş bankalar işaretli; tek talep, tek e-imza. "Önizle" UYAP'ta hazırlar ama göndermez.
    const DP_BANKA_MASRAF = 28.70;   // banka başına (UYAP'ın 28.11.2026 değeri); gönderimde UYAP'ın o günkü masrafı esas alınır
    function dpBankaPlani(s) {
        const dp = d.dp, k = s.veri.kunye, p = dp.bankaPlan;
        if (!p) return null;
        const v = dpBankaDurumlari(s, p.bag);
        const kap = e('div', { sinif: 'sg-kutu dp-banka-plan', role: 'group', 'aria-label': 'Banka haczi talebi planı' });
        if (!v) {
            kap.appendChild(e('div', { metin: 'Bu borçlunun olumlu banka sorgusu yok.' }));
            kap.appendChild(e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kapat', onclick: function() { dp.bankaPlan = null; aktifCiz(); } }));
            return kap;
        }
        if (!p.secim) { p.secim = {}; v.bankalar.forEach(function(x) { if (x.durum === 'gitmedi') p.secim[x.anahtar] = true; }); }
        const secili = v.bankalar.filter(function(x) { return x.anahtar && p.secim[x.anahtar]; });
        const calisiyor = dosyaIsSuruyor(k.id);
        kap.appendChild(e('div', { stil: 'font-weight:600', metin: 'Bankalara haciz talebi · ' + v.borclu }));
        kap.appendChild(e('div', { sinif: 'dp-not', stil: 'margin-top:2px', metin: 'Son banka sorgusu ' + v.sorgu + '. Haciz gitmemiş bankalar işaretli; hepsi tek talepte, tek e-imzayla gider.' }));
        const liste = e('div', { sinif: 'dp-banka-liste' });
        v.bankalar.forEach(function(x) {
            const kutu = e('input', { type: 'checkbox', disabled: x.durum === 'listede_yok' || calisiyor });
            kutu.checked = !!(x.anahtar && p.secim[x.anahtar]);
            kutu.addEventListener('change', function() { p.secim[x.anahtar] = kutu.checked; aktifCiz(); });
            const ton = x.durum === 'gitmedi' ? 'uyari' : x.durum === 'gitti' ? 'iyi' : x.durum === 'belirsiz' ? 'bekle' : 'kritik';
            liste.appendChild(e('label', { sinif: 'dp-banka-satir' }, [kutu, e('span', { metin: x.ad }), dpHap(x.metin, ton)]));
        });
        kap.appendChild(liste);
        const tutar = Math.round(secili.length * DP_BANKA_MASRAF * 100) / 100;
        kap.appendChild(e('div', { stil: 'margin-top:6px;font-weight:600', metin: secili.length
            ? secili.length + ' banka · masraf yaklaşık ' + dpPara(tutar) + ' (banka başına ' + dpPara(DP_BANKA_MASRAF) + '; e-Barobirlik kartından) · UYAP\'a 6 istek + e-imza'
            : 'Banka seçilmedi.' }));
        kap.appendChild(e('div', { sinif: 'dp-not', metin: 'Evrak Ayarlar → Haciz talepleri\'ndeki seçimle (89/1 haciz ihbarnamesi ya da müzekkere). Bütün hesap türleri; gerçek kişide maaş hesabı hariç; doğmuş ve doğacak hak ve alacaklar dahil. Gönderim geri alınamaz. "Önizle" talebi UYAP\'ta hazırlayıp metnini gösterir, göndermez (5 istek, masraf yok).' }));
        const govde = function(onizleme) { return { taraf: false, tebligat: false, banka_haczi: { bag: p.bag, anahtarlar: secili.map(function(x) { return x.anahtar; }), onizleme: onizleme } }; };
        kap.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'E-imzala ve gönder (' + secili.length + ' banka)', disabled: calisiyor || !secili.length,
                onclick: async function() { await dosyaGuncelle(k.id, govde(false)); aktifCiz(); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Önizle (göndermeden)', disabled: calisiyor || !secili.length,
                onclick: async function() { await dosyaGuncelle(k.id, govde(true)); aktifCiz(); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { dp.bankaPlan = null; aktifCiz(); } })]));
        if (dp.isKarti === 'banka') kap.appendChild(dosyaIsKutusu(k.id));
        return kap;
    }
    // ── Alacaklı olduğu dosyaya haciz (05.12.2026; alacak_haczi_gonder.rs) ──
    // Dosya penceresi → Sorgu sonuçları → İcra Dosyası: bulunan dosyalar işaretlenir; hepsi tek talepte, tek e-imzayla
    // (UYAP talep kodu 7, portalın "Haciz Talebine Ekle"si). Bulunan dosyanın UYAP kimliği oturuma bağlı: sorgu bu
    // program açıkken son 60 dakikada yapılmadıysa sunucu sorguyu yeniler (1 sorgu hakkı; hak yoksa göndermez).
    // ── Sorguda bulunan varlığa haciz (05.12.2026; varlik_haczi_gonder.rs): araç (taşınmaz ve SGK sırada). Seçilenler tek
    // talepte, tek e-imzayla. Anahtar sunucudaki ile aynı (araç: maskeli plaka | marka | model yılı).
    const dpVarlikAnahtar = function(x) {   // teb::tr_kucuk ile aynı: Türkçe harfler sadeleşir, boşluk atılır
        return String(x == null ? '' : x).replace(/[İIı]/g, 'i').replace(/[Şş]/g, 's').replace(/[Ğğ]/g, 'g').replace(/[Üü]/g, 'u')
            .replace(/[Öö]/g, 'o').replace(/[Çç]/g, 'c').toLowerCase().replace(/\s+/g, '');
    };
    const DP_VARLIK = {
        arac: { sorgu: 'arac', ad: 'araç', dugme: 'Araçlara haciz gönder',
            liste: function(son) { return son.araclar || []; },
            anahtar: function(x) { return dpVarlikAnahtar(x.plaka_maskeli) + '|' + dpVarlikAnahtar(x.marka) + '|' + dpVarlikAnahtar(x.model_yili); },
            metin: function(x) { return [x.plaka || x.plaka_maskeli, [x.marka, x.ticari_ad, x.model_yili].filter(Boolean).join(' '), x.cins].filter(Boolean).join(' · '); },
            secili: function(x) { return !x.bizim_haciz || x.bizim_dustu; },
            hap: function(x) { return x.bizim_haciz ? (x.bizim_dustu ? dpHap('Haczimiz düşmüş (' + x.bizim_haciz + ')', 'uyari') : dpHap('Haczimiz var ' + x.bizim_haciz, 'iyi')) : null; },
            not: 'Haczimiz olmayan ya da düşmüş araçlar işaretli. Şerh tipi "Haciz"; araç haczi talebi UYAP\'ta masrafsız.' },
        tasinmaz: { sorgu: 'tapu', ad: 'taşınmaz', dugme: 'Taşınmazlara haciz gönder',
            liste: function(son) { return (son.tasinmazlar || []).filter(function(x) { return x.tasinmaz_id != null; }); },
            anahtar: function(x) { return String(x.tasinmaz_id); },
            metin: function(x) { return [x.il + '/' + x.ilce, x.mahalle, x.ada + ' ada ' + x.parsel + ' parsel', x.nitelik].filter(Boolean).join(' · '); },
            secili: function(x) { return !(x.hisseler || []).some(function(h) { return h.bizim_haciz && !h.bizim_dustu; }); },
            hap: function(x) { const h = (x.hisseler || []).find(function(h) { return h.bizim_haciz; }); return h ? (h.bizim_dustu ? dpHap('Haczimiz düşmüş (' + h.bizim_haciz + ')', 'uyari') : dpHap('Haczimiz var ' + h.bizim_haciz, 'iyi')) : null; },
            not: 'Haczimiz olmayan ya da düşmüş taşınmazlar işaretli. Masraf taşınmaz başına UYAP\'ın o günkü tutarı (e-Barobirlik kartından).' },
        sgk: { sorgu: 'sgk_haciz', ad: 'SGK kaydı', dugme: 'SGK haczi gönder',
            liste: function(son) { return (son.kayitlar || []).filter(function(x) { return x.talep; }); },
            anahtar: function(x) { return dpVarlikAnahtar(x.tur); },
            metin: function(x) { return x.tur; },
            secili: function() { return true; },
            hap: function() { return null; },
            not: 'Yalnız UYAP\'ın "talep eklenebilir" dediği kayıtlar listelenir. UYAP\'ın uyarısı: SGK\'daki maaş kaydı için Maaş haczi kullanılır; bu talep hastane, eczane, optik gibi hak edişler içindir.' }
    };
    function dpVarlikPlaniAc(kalem, bag) {
        const dp = d.dp;
        if (!dp) return;
        dp.varlikAcik = kalem + ':' + bag;
        dp.sekme = 'yapilacak'; dp.kaydir = 0;
        aktifCiz();
        setTimeout(function() { const el = document.querySelector('#cu-dp [data-bolum="yapilacaklar"] .dp-varlik-plan'); if (el) el.scrollIntoView({ block: 'center' }); }, 0);
    }
    function dpVarlikPlani(v, bag, kalem, son) {
        const dp = d.dp, k = v.kunye, c = DP_VARLIK[kalem];
        const st = (dp.varlik || (dp.varlik = {}));
        const p = st[kalem + ':' + bag] || (st[kalem + ':' + bag] = { secim: null, onay: false });
        const l = c.liste(son);
        // Sorgu ya da gönderim kaydı değişince seçim yeniden kurulur (gönderilen kayıt işaretli kalmasın).
        const imza = (son.zaman || '') + '|' + (son.program || []).length;
        if (p.imza !== imza) { p.secim = null; p.imza = imza; p.onay = false; }
        if (!p.secim) { p.secim = {}; l.forEach(function(x) { if (c.secili(x) && !dpProgramGitti(dpProgramKaydi(son, c.anahtar(x)))) p.secim[c.anahtar(x)] = true; }); }
        const secili = l.filter(function(x) { return p.secim[c.anahtar(x)]; });
        const calisiyor = dosyaIsSuruyor(k.id);
        const kap = e('div', { sinif: 'sg-kutu dp-varlik-plan', role: 'group', 'aria-label': c.ad + ' haczi talebi', stil: 'margin:6px 0' });
        kap.appendChild(e('div', { stil: 'font-weight:600', metin: c.dugme.replace(' gönder', '') + ' talebi · ' + l.length + ' kayıt (sorgu ' + (son.zaman || '') + ')' }));
        l.forEach(function(x) {
            const kutu = e('input', { type: 'checkbox', disabled: calisiyor });
            kutu.checked = !!p.secim[c.anahtar(x)];
            kutu.addEventListener('change', function() { p.secim[c.anahtar(x)] = kutu.checked; p.onay = false; aktifCiz(); });
            kap.appendChild(e('label', { sinif: 'dp-banka-satir' }, [kutu, e('span', { metin: c.metin(x) }), c.hap(x), dpProgramHap(dpProgramKaydi(son, c.anahtar(x)))]));
        });
        kap.appendChild(e('div', { sinif: 'dp-not', metin: c.not + ' Hepsi tek talepte, tek e-imzayla.' + (kalem === 'arac' ? ' Sorgu bu program açıkken son 60 dakikada yapılmadıysa araç sorgusu yenilenir (1 sorgu hakkı; hak yoksa gönderilmez, ücretli sorguya girilmez).' : '') + ' Gönderim geri alınamaz; önce "Önizle" ile UYAP\'ın hazırladığı metni görün.' }));
        const govde = function(onizleme) { return { taraf: false, tebligat: false, varlik_haczi: { kalem: kalem, bag: bag, secim: secili.map(c.anahtar), onizleme: onizleme } }; };
        kap.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Önizle (göndermeden)', disabled: calisiyor || !secili.length,
                onclick: async function() { p.onay = false; await dosyaGuncelle(k.id, govde(true)); aktifCiz(); } }),
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'E-imzala ve gönder (' + secili.length + ')', disabled: calisiyor || !secili.length,
                onclick: async function() {
                    if (!p.onay) { p.onay = true; aktifCiz(); return; }
                    p.onay = false; await dosyaGuncelle(k.id, govde(false)); aktifCiz(); } })]));
        if (p.onay) kap.appendChild(e('div', { sinif: 'dp-nf-hata', role: 'alert', metin: secili.length + ' ' + c.ad + ' için haciz talebi e-imzayla UYAP\'a gönderilecek: ' + secili.map(c.metin).join('; ') + '. Onaylıyorsanız "E-imzala ve gönder"e yeniden basın.' }));
        if (dp.isKarti === 'varlik') kap.appendChild(dosyaIsKutusu(k.id));
        return kap;
    }
    function dpAlacakPlaniAc(bag) {
        const dp = d.dp;
        if (!dp) return;
        dp.alacakAcik = bag;
        dp.sekme = 'yapilacak'; dp.kaydir = 0;
        aktifCiz();
        setTimeout(function() { const el = document.querySelector('#cu-dp [data-bolum="yapilacaklar"] .dp-alacak-plan'); if (el) el.scrollIntoView({ block: 'center' }); }, 0);
    }
    function dpAlacakPlani(v, b, son) {
        const dp = d.dp, k = v.kunye;
        const anahtar = function(f) { return f.anahtar || (dpTrKucuk(f.birim).replace(/\s+/g, ' ').trim() + '|' + dpTrKucuk(f.dosya_no).replace(/\s+/g, ' ').trim()); };
        const st = (dp.alacak || (dp.alacak = {}));
        const p = st[b.bag] || (st[b.bag] = { secim: null });
        const imza = (son.zaman || '') + '|' + (son.program || []).length;
        if (p.imza !== imza) { p.secim = null; p.imza = imza; p.onay = false; }
        const gitti = function(f) { return dpProgramGitti(dpProgramKaydi(son, anahtar(f))); };
        // Talep UYAP'ın evrak listesinde sorgudan sonra görülüyorsa ya da her dosyaya programdan gittiyse plan gösterilmez.
        const hz = d.secili && d.secili.haciz;
        const uyapta = dpHacizTalebi('alacak', dpIsoYap(son.zaman), hz);
        const suren = dpSurenZincirler('alacak', hz)[0];
        if (!uyapta.gonderildi && suren) { uyapta.gonderildi = true; uyapta.metin = 'Haczimiz sürüyor: talep ' + suren.talep_gunu + (suren.grup_etiket ? ' · ' + suren.grup_etiket : ''); }
        if (uyapta.gonderildi || (son.dosyalar.length && son.dosyalar.every(gitti))) {
            const g = son.dosyalar.map(function(f) { return dpProgramKaydi(son, anahtar(f)); }).filter(dpProgramGitti).map(function(x) { return x.gun; }).sort().pop();
            return e('div', { sinif: 'sg-kutu dp-alacak-plan', stil: 'margin:6px 0' }, [e('div', { stil: 'font-weight:600', metin: 'Alacaklı olduğu dosyalar (' + son.dosyalar.length + ') · haciz talebi ' + (uyapta.gonderildi ? uyapta.metin.toLocaleLowerCase('tr-TR') : 'programdan gönderildi ' + gunMetni(g)) })]
                .concat(son.dosyalar.map(function(f) { return e('div', { sinif: 'alt', metin: f.birim + ' ' + f.dosya_no + (f.durum ? ' · ' + f.durum : '') }); })));
        }
        if (!p.secim) { p.secim = {}; son.dosyalar.forEach(function(f) { if ((dpTrKucuk(f.durum).indexOf('açık') >= 0 || dpTrKucuk(f.durum).indexOf('acik') >= 0) && !gitti(f)) p.secim[anahtar(f)] = true; }); }
        const secili = son.dosyalar.filter(function(f) { return p.secim[anahtar(f)]; });
        const calisiyor = dosyaIsSuruyor(k.id);
        const mts = /mts|merkezi takip/i.test(String(k.tur || k.dosya_tur || ''));
        const kap = e('div', { sinif: 'sg-kutu dp-alacak-plan', role: 'group', 'aria-label': 'Alacaklı olduğu dosyalar ve haciz talebi', stil: 'margin:6px 0' });
        kap.appendChild(e('div', { stil: 'font-weight:600', metin: 'Alacaklı olduğu dosyalar (' + son.dosyalar.length + ') · haciz talebi' }));
        son.dosyalar.forEach(function(f) {
            const kutu = e('input', { type: 'checkbox', disabled: calisiyor || mts });
            kutu.checked = !!p.secim[anahtar(f)];
            kutu.addEventListener('change', function() { p.secim[anahtar(f)] = kutu.checked; aktifCiz(); });
            kap.appendChild(e('label', { sinif: 'dp-banka-satir' }, [kutu, e('span', { metin: [f.birim + ' ' + f.dosya_no, f.tur, f.durum, f.acilis ? 'açılış ' + f.acilis : '', f.takip_yolu].filter(Boolean).join(' · ') }),
                f.dayanak_belge ? dpHap('Dayanak belge gerekir', 'uyari') : null, dpProgramHap(dpProgramKaydi(son, anahtar(f)))]));
        });
        if (mts) { kap.appendChild(e('div', { sinif: 'dp-not', metin: 'MTS dosyasında UYAP bu talebi göstermez.' })); return kap; }
        kap.appendChild(e('div', { sinif: 'dp-not', metin: 'Seçilen dosyalardaki alacağa haciz: hepsi tek talepte, tek e-imzayla; masraf dosya başına UYAP\'ın o günkü tutarı (e-Barobirlik kartından). Sorgu bu program açıkken son 60 dakikada yapılmadıysa İcra Dosyası sorgusu yenilenir (1 sorgu hakkı; hak yoksa gönderilmez, ücretli sorguya girilmez). Gönderim geri alınamaz; önce "Önizle" ile UYAP\'ın hazırladığı metni görün.' }));
        const govde = function(onizleme) { return { taraf: false, tebligat: false, alacak_haczi: { bag: b.bag, dosyalar: secili.map(function(f) { return { birim: f.birim, dosya_no: f.dosya_no }; }), onizleme: onizleme } }; };
        kap.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Önizle (göndermeden)', disabled: calisiyor || !secili.length,
                onclick: async function() { await dosyaGuncelle(k.id, govde(true)); aktifCiz(); } }),
            e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'E-imzala ve gönder (' + secili.length + ' dosya)', disabled: calisiyor || !secili.length,
                onclick: async function() {
                    if (!p.onay) { p.onay = true; aktifCiz(); return; }
                    p.onay = false; await dosyaGuncelle(k.id, govde(false)); aktifCiz(); } })]));
        if (p.onay) kap.appendChild(e('div', { sinif: 'dp-nf-hata', role: 'alert', metin: secili.length + ' dosyaya alacak haczi talebi e-imzayla UYAP\'a gönderilecek: ' + secili.map(function(f) { return f.birim + ' ' + f.dosya_no; }).join(', ') + '. Onaylıyorsanız "E-imzala ve gönder"e yeniden basın.' }));
        if (dp.isKarti === 'alacak') kap.appendChild(dosyaIsKutusu(k.id));
        return kap;
    }
    // ── Ne yapılacak → Talep gönder (01.12.2026; talep_gonder.rs) ──
    // Talep türleri UYAP'tan okunur (3–6 istek, pencere açıkken tutulur). Formu basit türler (sunucunun DESTEKLENEN
    // listesi) sepete eklenir; aynı gruptaki talepler tek evrakta, tek e-imzayla gider. Öbürleri UYAP'ın kendi ekranında.
    const DP_TALEP_GRUPLARI = [['0', 'Haciz'], ['1', 'Tebligat'], ['2', 'Genel']];
    function dpTrKucuk(x) { return String(x == null ? '' : x).toLocaleLowerCase('tr-TR'); }
    const DP_TALEP_FORMU = { 3: 'yok', 13: 'aciklama', 21: 'aciklama', 32: 'aciklama', 33: 'aciklama', 34: 'aciklama', 38: 'aciklama', 45: 'aciklama', 46: 'aciklama', 47: 'aciklama',
        14: 'iban', 15: 'iban', 37: 'iban', 16: 'plaka', 17: 'plaka', 18: 'calisma', 19: 'tarih_aciklama', 20: 'tarih', 23: 'aciklama', 26: 'kapanma', 35: 'belge', 36: 'mal', 39: 'tahsilat' };
    function dpTarihMetni(iso) { const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso || ''); return m ? m[3] + '.' + m[2] + '.' + m[1] : ''; }
    function dpTalepKarti(sayfa, s) {
        const dp = d.dp, v = s.veri, k = v.kunye;
        const calisiyor = dosyaIsSuruyor(k.id);
        const kart = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'talep' }, [e('h3', { metin: 'Talep gönder' })]);
        const tt = dp.talepTurleri;
        if (!tt) {
            kart.appendChild(e('div', { sinif: 'dp-not', metin: 'UYAP\'ın bu dosyada gönderilebilecek talepleri (haciz, tebligat, genel) okunur; seçenek listeleri gerekirse birlikte. UYAP\'a 3–6 istek; UYAP\'ta bir şey değişmez.' }));
            kart.appendChild(e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Talep türlerini UYAP\'tan al', disabled: calisiyor,
                onclick: async function() { await dosyaGuncelle(k.id, { taraf: false, tebligat: false, talep_turleri: true }); aktifCiz(); } })]));
            if (dp.isKarti === 'talep') kart.appendChild(dosyaIsKutusu(k.id));
            sayfa.appendChild(kart);
            return;
        }
        const borclular = v.taraflar.filter(function(x) { return x.rol === 'borclu' && !x.uyapta_gorulmedi; });
        const st = dp.talep || (dp.talep = { bag: borclular.length ? borclular[0].bag : null, grup: '2', sepet: { '0': [], '1': [], '2': [] }, form: null, suz: '' });
        const sepet = st.sepet[st.grup];
        // Üst satır: borçlu ve grup.
        const ust = e('div', { sinif: 'dp-talep-ust' });
        if (borclular.length > 1) {
            const sec = e('select', { 'aria-label': 'Talebin borçlusu', disabled: calisiyor }, borclular.map(function(b) { const o = e('option', { value: String(b.bag), metin: b.ad }); if (b.bag === st.bag) o.selected = true; return o; }));
            sec.addEventListener('change', function() { st.bag = Number(sec.value); aktifCiz(); });
            ust.appendChild(sec);
        } else if (borclular.length) ust.appendChild(e('b', { metin: borclular[0].ad }));
        ust.appendChild(e('div', { sinif: 'i-seg', role: 'tablist' }, DP_TALEP_GRUPLARI.map(function(g) {
            const n = (tt.turler || []).filter(function(x) { return x.grup === g[0]; }).length;
            return e('button', { type: 'button', sinif: st.grup === g[0] ? 'on' : '', metin: g[1] + ' (' + n + ')' + (st.sepet[g[0]].length ? ' · sepette ' + st.sepet[g[0]].length : ''),
                onclick: function() { st.grup = g[0]; st.form = null; aktifCiz(); } });
        })));
        const suz = e('input', { type: 'search', placeholder: 'Talep adında ara', 'aria-label': 'Talep türü süzgeci', value: st.suz || '' });
        suz.addEventListener('input', function() { st.suz = suz.value; liste.replaceWith(listeCiz()); });
        ust.appendChild(suz);
        kart.appendChild(ust);
        if (!st.bag) { kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Dosyada borçlu yok ya da taraflar UYAP\'tan alınmadı.' })); sayfa.appendChild(kart); return; }
        const sec = tt.secenekler || {};
        function formCiz(x) {
            const tur = DP_TALEP_FORMU[x.kod];
            const f = e('div', { sinif: 'dp-talep-form' });
            const girdi = {};
            const satir = function(ad, el) { f.appendChild(e('label', { sinif: 'dp-talep-alan' }, [e('span', { metin: ad }), el])); return el; };
            const aciklama = function(zorunlu) { const t = satir('Açıklama' + (zorunlu ? '' : ' (isteğe bağlı)'), e('textarea', { rows: 2, maxlength: 250 })); return function() { girdi.aciklama = t.value.trim(); }; };
            const secimKutusu = function(ad, l) {
                const el = satir(ad, e('select', {}, [e('option', { value: '', metin: '— seçin —' })].concat((l || []).map(function(o, i) { return e('option', { value: String(i), metin: o.name }); }))));
                return function() { const o = (l || [])[Number(el.value)]; if (el.value !== '' && o) girdi.secim = { value: o.value, name: o.name }; };
            };
            const okuyucular = [];
            if (tur === 'aciklama' || tur === 'tarih_aciklama' || tur === 'calisma' || tur === 'kapanma' || tur === 'belge' || tur === 'mal' || tur === 'tahsilat') okuyucular.push(aciklama(false));
            if (tur === 'iban') {
                const kime = satir('Hesap kime ait', e('select', {}, [['', '— seçin —'], ['A', 'Alacaklı'], ['V', 'Vekil']].map(function(o) { return e('option', { value: o[0], metin: o[1] }); })));
                const iban = satir('IBAN', e('input', { type: 'text', placeholder: 'TR00 0000 0000 0000 0000 0000 00', maxlength: 34 }));
                okuyucular.push(function() { girdi.hesap_kime_ait = kime.value; girdi.iban = iban.value.replace(/^\s*TR/i, ''); });
            }
            if (tur === 'plaka') { const p = satir('Plaka', e('input', { type: 'text', maxlength: 12 })); okuyucular.push(function() { girdi.plaka = p.value.trim(); }); }
            if (tur === 'calisma') okuyucular.push(secimKutusu('Çalışma durumu', sec.calisma));
            if (tur === 'kapanma') okuyucular.push(secimKutusu('Kapanma nedeni', sec.kapanma));
            if (tur === 'mal') okuyucular.push(secimKutusu('Mal tipi', sec.mal));
            if (tur === 'belge') {
                const b = satir('Belge tipi', e('select', {}, [['', '— seçin —'], ['0', 'Geçici Rehin Açığı'], ['1', 'Kesin Rehin Açığı']].map(function(o) { return e('option', { value: o[0], metin: o[1] }); })));
                okuyucular.push(function() { girdi.belge_tip = b.value; });
            }
            if (tur === 'tarih' || tur === 'tarih_aciklama' || tur === 'tahsilat') {
                const t = satir(tur === 'tahsilat' ? 'Tahsilat tarihi' : 'Haciz tarihi', e('input', { type: 'date' }));
                okuyucular.push(function() { girdi.tarih = dpTarihMetni(t.value); });
            }
            if (tur === 'tahsilat') { const tu = satir('Tahsilat tutarı (TL)', e('input', { type: 'number', min: '0', step: '0.01' })); okuyucular.push(function() { girdi.tutar = Number(tu.value) || 0; }); }
            if (tur === 'yok') f.appendChild(e('div', { sinif: 'dp-not', metin: 'Bu talep seçenek istemez (posta çeki sorgusu olumlu olmalı).' }));
            f.appendChild(e('div', { sinif: 'i-eylem' }, [
                e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Sepete ekle', onclick: function() {
                    okuyucular.forEach(function(o) { o(); });
                    const hata = dpTalepDenetle(x, tur, girdi);
                    if (hata) { bildir(hata, 'hata'); return; }
                    if (x.kod === 3 && sepet.some(function(r) { return r.kod === 3; })) { bildir('Bu talep sepette zaten var.', 'hata'); return; }
                    sepet.push(Object.assign({ kod: x.kod, ad: x.ad, masraf: tur === 'calisma' && girdi.secim && (String(girdi.secim.value) === '2' || String(girdi.secim.value) === '3') ? 0 : x.masraf }, girdi));
                    st.form = null; aktifCiz();
                } }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { st.form = null; aktifCiz(); } })]));
            return f;
        }
        function listeCiz() {
            const z = dpTrKucuk(st.suz || '').trim();
            const l = (tt.turler || []).filter(function(x) { return x.grup === st.grup && (!z || dpTrKucuk(x.ad + ' ' + x.uzun_ad).indexOf(z) >= 0); });
            const kap = e('div', { sinif: 'dp-talep-liste' });
            if (!l.length) kap.appendChild(e('div', { sinif: 'dp-not', metin: z ? 'Bu aramaya uyan talep yok.' : 'UYAP bu grupta talep listelemedi (dosya durumu izin vermiyor olabilir).' }));
            l.forEach(function(x) {
                let eylem;
                if (x.kod === 4) eylem = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Bankalara haciz gönder…', onclick: function() { dpBankaPlaniAc(st.bag); } });
                else if (x.kod === 1) eylem = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Maaş haczi kartı', onclick: function() {
                    const el = document.querySelector('#cu-dp [data-bolum="maas"]'); if (el) el.scrollIntoView({ block: 'start' }); else uyaptaAc(k.uyap); } });
                else if (x.destek) eylem = e('button', { sinif: 'i-d kucuk', type: 'button', metin: st.form === x.kod ? 'Form açık' : 'Sepete ekle…', disabled: calisiyor || st.form === x.kod,
                    onclick: function() { st.form = x.kod; aktifCiz(); } });
                else eylem = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'UYAP\'ta aç', title: 'Bu talebin formu programda yok: dosya UYAP\'ta açılır (Borçlu Bilgileri → Talep Gönder)', onclick: function() { uyaptaAc(k.uyap); } });
                const satir = e('div', { sinif: 'dp-talep-satir' }, [e('div', { sinif: 'dp-yp-metin' }, [e('b', { metin: x.ad }),
                    e('div', { sinif: 'alt', metin: (x.uzun_ad && x.uzun_ad !== x.ad ? x.uzun_ad + ' · ' : '') + (x.masraf ? 'masraf ' + dpPara(x.masraf) + (x.kod === 4 ? ' (banka başına)' : '') : 'masrafsız') })]), eylem]);
                kap.appendChild(satir);
                if (st.form === x.kod) kap.appendChild(formCiz(x));
            });
            return kap;
        }
        let liste = listeCiz();
        kart.appendChild(liste);
        // Sepet.
        if (sepet.length) {
            const toplam = Math.round(sepet.reduce(function(t, r) { return t + (Number(r.masraf) || 0); }, 0) * 100) / 100;
            const sk = e('div', { sinif: 'sg-kutu dp-talep-sepet', role: 'group', 'aria-label': 'Talep sepeti' }, [e('div', { stil: 'font-weight:600', metin: 'Sepet · ' + DP_TALEP_GRUPLARI.find(function(g) { return g[0] === st.grup; })[1] + ' talepleri (' + sepet.length + ')' })]);
            sepet.forEach(function(r, i) {
                const ozet = [r.aciklama, r.plaka, r.iban ? 'TR' + r.iban.replace(/\D/g, '') : '', r.secim && r.secim.name, r.tarih, r.tutar ? dpPara(r.tutar) : ''].filter(Boolean).join(' · ');
                sk.appendChild(e('div', { sinif: 'dp-talep-satir' }, [e('div', { sinif: 'dp-yp-metin' }, [e('b', { metin: r.ad }), e('div', { sinif: 'alt', metin: (ozet || 'seçeneksiz') + ' · ' + (r.masraf ? dpPara(r.masraf) : 'masrafsız') })]),
                    e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kaldır', disabled: calisiyor, onclick: function() { sepet.splice(i, 1); aktifCiz(); } })]));
            });
            sk.appendChild(e('div', { stil: 'margin-top:6px;font-weight:600', metin: (toplam ? 'Masraf ' + dpPara(toplam) + ' (e-Barobirlik kartından)' : 'Masrafsız') + ' · UYAP\'a 5 istek + e-imza · tek evrak' }));
            sk.appendChild(e('div', { sinif: 'dp-not', metin: 'Gönderim geri alınamaz. "Önizle" talebi UYAP\'ta hazırlayıp metnini gösterir, göndermez (4 istek, masraf yok).' }));
            const govde = function(onizleme) {
                return { taraf: false, tebligat: false, talep: { bag: st.bag, grup: st.grup, onizleme: onizleme, satirlar: sepet.map(function(r) {
                    const x = { kod: r.kod };
                    ['aciklama', 'hesap_kime_ait', 'iban', 'plaka', 'secim', 'tarih', 'tutar', 'belge_tip'].forEach(function(a) { if (r[a] != null && r[a] !== '') x[a] = r[a]; });
                    return x;
                }) } };
            };
            sk.appendChild(e('div', { sinif: 'i-eylem' }, [
                e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'E-imzala ve gönder (' + sepet.length + ' talep)', disabled: calisiyor,
                    onclick: async function() { await dosyaGuncelle(k.id, govde(false)); st.sepet[st.grup] = []; aktifCiz(); } }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Önizle (göndermeden)', disabled: calisiyor, onclick: async function() { await dosyaGuncelle(k.id, govde(true)); aktifCiz(); } }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Sepeti boşalt', disabled: calisiyor, onclick: function() { st.sepet[st.grup] = []; aktifCiz(); } })]));
            kart.appendChild(sk);
        }
        kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Talep türleri UYAP\'tan alındı: ' + (tt.zaman || '') + '. "UYAP\'ta aç" yazan taleplerin formu programda henüz yok.' }));
        if (dp.isKarti === 'talep') kart.appendChild(dosyaIsKutusu(k.id));
        sayfa.appendChild(kart);
    }
    // Formun arayüzdeki denetimi (sunucu yeniden denetler; portalın uyarı metinleri).
    function dpTalepDenetle(x, tur, g) {
        if (tur === 'iban') { if (!g.hesap_kime_ait) return 'Hesabın kime ait olduğunu seçin.'; if (String(g.iban || '').replace(/\D/g, '').length !== 24) return 'IBAN, TR\'den sonra 24 rakam olmalı.'; }
        if (tur === 'plaka' && !g.plaka) return 'Plaka girin.';
        if ((tur === 'calisma' || tur === 'kapanma' || tur === 'mal') && !g.secim) return 'Listeden seçin.';
        if (tur === 'belge' && !g.belge_tip) return 'Belge tipini seçin.';
        if ((tur === 'tarih' || tur === 'tarih_aciklama' || tur === 'tahsilat') && !g.tarih) return 'Tarihi seçin.';
        if (tur === 'tahsilat' && !(g.tutar > 0)) return 'Tahsilat tutarını girin.';
        return '';
    }
    // ── Ne yapılacak → Ödeme (01.12.2026): mahkemenin kaydettiği harç / masraf (UYAP Ödeme → "Mahkeme Tarafından
    // Kaydedilmiş"). Liste 2 istek; ödeme e-barobirlik kartla, öncesinde liste yeniden alınır (tutar değiştiyse ödenmez).
    function dpOdemeKarti(sayfa, s) {
        const dp = d.dp, k = s.veri.kunye;
        const calisiyor = dosyaIsSuruyor(k.id);
        const kart = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'odeme' }, [e('h3', { metin: 'Ödeme' })]);
        const ok = dp.odemeKalemleri;
        const al = e('button', { sinif: 'i-d kucuk' + (ok ? '' : ' ana'), type: 'button', metin: ok ? 'Listeyi yeniden al' : 'Mahkemenin kaydettiği harç ve masrafları UYAP\'tan al', disabled: calisiyor,
            title: 'UYAP\'ın Ödeme → "Mahkeme Tarafından Kaydedilmiş" listesi; 2 istek, UYAP\'ta bir şey değişmez',
            onclick: async function() { await dosyaGuncelle(k.id, { taraf: false, tebligat: false, odeme_listesi: true }); aktifCiz(); } });
        if (!ok) {
            kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Mahkemenin (icra dairesinin) dosyaya kaydettiği, ödenmeyi bekleyen harç ve masraf kalemleri okunur. UYAP\'a 2 istek.' }));
            kart.appendChild(e('div', { sinif: 'i-eylem' }, [al]));
        } else {
            const l = ok.kalemler || [];
            const secim = dp.odemeSecim || (dp.odemeSecim = {});
            kart.appendChild(e('div', { sinif: 'dp-not', metin: 'UYAP\'tan alındı: ' + (ok.zaman || '') + '.' }));
            if (!l.length) kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Mahkemenin kaydettiği, ödenecek harç / masraf yok.' }));
            l.forEach(function(x) {
                const kutu = e('input', { type: 'checkbox', disabled: calisiyor });
                kutu.checked = !!secim[x.kayit];
                kutu.addEventListener('change', function() { secim[x.kayit] = kutu.checked; aktifCiz(); });
                const tarih = typeof x.tarih === 'number' ? new Date(x.tarih).toLocaleString('tr-TR', { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' }) : (x.tarih || '');
                kart.appendChild(e('label', { sinif: 'dp-banka-satir dp-odeme-satir' }, [kutu,
                    e('div', { sinif: 'dp-yp-metin' }, [e('b', { metin: (x.aciklama || 'Kalem') + ' · ' + dpPara(x.tutar) }),
                        e('div', { sinif: 'alt', metin: [tarih].concat((x.kalemler || []).map(function(m) { return m.tur + ': ' + m.ad + (m.adet ? ' × ' + m.adet : '') + (m.miktar != null ? ' ' + dpPara(m.miktar) : ''); })).filter(Boolean).join(' · ') })])]));
            });
            const secili = l.filter(function(x) { return secim[x.kayit]; });
            const toplam = Math.round(secili.reduce(function(t, x) { return t + (Number(x.tutar) || 0); }, 0) * 100) / 100;
            if (l.length) {
                kart.appendChild(e('div', { stil: 'margin-top:6px;font-weight:600', metin: secili.length ? secili.length + ' kalem · ödenecek ' + dpPara(toplam) + ' (e-Barobirlik kartından) · UYAP\'a 3 istek' : 'Ödenecek kalemi seçin.' }));
                kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Ödeme geri alınamaz. Ödemeden hemen önce liste yeniden alınır; kalemler ya da tutar değiştiyse ödeme yapılmaz.' }));
            }
            kart.appendChild(e('div', { sinif: 'i-eylem' }, [
                l.length ? e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'e-Barobirlik kartla öde (' + dpPara(toplam) + ')', disabled: calisiyor || !secili.length,
                    onclick: async function() { await dosyaGuncelle(k.id, { taraf: false, tebligat: false, odeme: { kayitlar: secili.map(function(x) { return x.kayit; }), tutar: toplam } }); aktifCiz(); } }) : null,
                al]));
        }
        kart.appendChild(e('div', { sinif: 'dp-talep-satir', stil: 'margin-top:8px' }, [e('div', { sinif: 'dp-yp-metin' }, [e('b', { metin: 'Genel ödeme (harç, masraf, tahsilat, pul)' }),
            e('div', { sinif: 'alt', metin: 'Kalem girerek ödeme şimdilik UYAP\'ın kendi ekranında (Ödeme → Genel).' })]),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'UYAP\'ta aç', onclick: function() { uyaptaAc(k.uyap); } })]));
        if (dp.isKarti === 'odeme') kart.appendChild(dosyaIsKutusu(k.id));
        sayfa.appendChild(kart);
    }
    // Ne oldu'daki bir bölümü açıp ona kaydırır (Ne yapılacak → "Göster").
    function dpBolumeGit(kod) {
        const dp = d.dp;
        if (!dp) return;
        dp.acik[kod] = true;
        dp.sekme = 'oldu'; dp.kaydir = 0;
        aktifCiz();
        setTimeout(function() { const el = document.querySelector('#cu-dp .dp-bolum[data-bolum="' + kod + '"]'); if (el) { el.open = true; el.scrollIntoView({ block: 'start' }); } }, 0);
    }
    // Ne yapılacak → "Yapılacaklar" (01.12.2026): dosyanın kayıtlı durumundan çıkan, tek düğmeli liste. Yeni işlev yok;
    // var olan düğmeler toplanır. UYAP'a istek atmaz (veri büro veritabanından; UYAP işi yalnız düğmeyle ve plan kutusuyla).
    function dpYapilacaklar(sayfa, s) {
        const v = s.veri, k = v.kunye, dp = d.dp;
        const l = [];
        const madde = function(ton, baslik, alt, eylem, ek) { l.push({ ton: ton, baslik: baslik, alt: alt, eylem: eylem, ek: ek || null }); };
        const goster = function(kod, ad) { return e('button', { sinif: 'i-d kucuk', type: 'button', metin: ad || 'Göster', onclick: function() { dpBolumeGit(kod); } }); };
        // 1. Olumlu sorguda haciz talebi gönderilmemiş.
        if (s.sorgu) dpSorguSatirlari(s).forEach(function(r) {
            if (!r.kalem || !r.talep || r.talep.gonderildi) return;
            const ad = DP_KALEM_ADI[r.kalem] || r.tur;
            let ek = null;
            if (DP_VARLIK[r.kalem] && dp.varlikAcik === r.kalem + ':' + r.bag) {
                const sb = ((s.sorgu && s.sorgu.borclular) || []).find(function(x) { return x.bag === r.bag; });
                const son = sb && sb.son && sb.son[DP_VARLIK[r.kalem].sorgu];
                ek = son ? dpVarlikPlani(v, r.bag, r.kalem, son) : e('div', { sinif: 'dp-not', metin: 'Bu borçlunun kayıtlı sorgu sonucu okunamadı; Ne oldu → Sorgu sonuçlarından bakın.' });
            }
            if (r.kalem === 'alacak' && dp.alacakAcik === r.bag) {
                const sb = ((s.sorgu && s.sorgu.borclular) || []).find(function(x) { return x.bag === r.bag; });
                const son = sb && sb.son && sb.son.icra_dosyasi;
                ek = son && (son.dosyalar || []).length ? dpAlacakPlani(v, { bag: r.bag }, son)
                    : e('div', { sinif: 'dp-not', metin: 'Bu borçlunun kayıtlı İcra Dosyası sonucu okunamadı; Ne oldu → Sorgu sonuçlarından bakın.' });
            }
            madde('uyari', r.borclu + ': ' + ad + ' haczi', r.tur + ' sorgusu olumlu (' + r.sonuc + (r.ayrinti ? ': ' + r.ayrinti : '') + ', ' + String(r.zaman || '').slice(0, 10) + '); haciz talebi gönderilmedi.',
                r.kalem === 'banka' ? e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Bankalara haciz gönder…', onclick: function() { dpBankaPlaniAc(r.bag); } })
                : DP_VARLIK[r.kalem] ? e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: dp.varlikAcik === r.kalem + ':' + r.bag ? 'Planı kapat' : DP_VARLIK[r.kalem].dugme + '…',
                    onclick: function() { if (dp.varlikAcik === r.kalem + ':' + r.bag) { dp.varlikAcik = null; aktifCiz(); } else dpVarlikPlaniAc(r.kalem, r.bag); } })
                : r.kalem === 'alacak' ? e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: dp.alacakAcik === r.bag ? 'Planı kapat' : 'Dosya alacağına haciz gönder…',
                    onclick: function() { if (dp.alacakAcik === r.bag) { dp.alacakAcik = null; aktifCiz(); } else dpAlacakPlaniAc(r.bag); } })
                : r.kalem === 'maas' && (r.isverenler || []).some(function(x) { return x.durum !== 'gonderildi'; })
                    ? e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Maaş haczi gönder…', onclick: function() { maasPlaniAc(r.isverenler.find(function(x) { return x.durum !== 'gonderildi'; })); } })
                    : goster('sorgu', 'Sorgu sonuçlarında göster'), ek);
        });
        // 2. Kesinleşmemiş borçlular (talimat dosyası hariç): sıradaki aşama.
        const borclular = v.taraflar.filter(function(x) { return x.rol === 'borclu' && !x.uyapta_gorulmedi; });
        if (!k.talimat) borclular.forEach(function(x) {
            if (!dpKesAdimlari(x, k).length) return;
            madde(x.asama === 'iade' ? 'uyari' : 'bilgi', x.ad + ': takip kesinleşmedi', 'Aşama: ' + (x.asama_metni || x.asama || 'bilinmiyor') + (x.kesinlesme_tarihi ? ' · kesinleşme günü ' + gunMetni(x.kesinlesme_tarihi) : '') + '.', goster('kesin', 'Kesinleşmede göster'));
        });
        // 3. İade dönen tebligatlar.
        (v.tebligatlar || []).filter(function(t) { return /iade/i.test([t.mazbata, t.ptt_durumu, t.teslim_sekli].join(' ')); }).forEach(function(t) {
            madde('uyari', 'İade dönen tebligat: ' + (t.tur || '') + ' · ' + (t.muhatap || t.borclu || ''), (t.barkod ? 'Barkod ' + t.barkod + ' · ' : '') + (t.mazbata || t.ptt_durumu || t.teslim_sekli) + (t.son_islem_tarihi ? ' · ' + t.son_islem_tarihi : '') + '.', goster('teb', 'Tebligatlarda göster'));
        });
        // 4. UYAP'tan hiç alınmamış dosya bilgisi.
        const mali = dp.mali;
        if (mali && !mali.hata) {
            if (!(mali.alim && mali.alim.tahsilat)) madde('bilgi', 'Dosya hesabı ve tahsilatlar alınmadı', 'Tahsilat, ödeme ve reddiyatlar UYAP\'tan henüz alınmadı (dosya başına 3 istek).', dpMaliDugmesi(k, false));
            if (!(mali.alim && mali.alim.safahat)) madde('bilgi', 'Safahat alınmadı', 'UYAP\'ın Safahat sekmesi henüz alınmadı (dosya başına 2 istek).', dpSafahatDugmesi(k, false));
        }
        const kart = e('section', { sinif: 'i-kart dp-kart dp-yapilacaklar', 'data-bolum': 'yapilacaklar' }, [e('h3', { metin: 'Yapılacaklar' + (l.length ? ' (' + l.length + ')' : '') })]);
        if (!l.length) kart.appendChild(e('div', { sinif: 'dp-not', metin: s.sorgu ? 'Kayıtlı bilgiye göre bekleyen bir şey yok.' : 'Sorgu bilgisi okunuyor…' }));
        l.forEach(function(x) {
            kart.appendChild(e('div', { sinif: 'dp-yp', stil: 'box-shadow:inset 3px 0 0 var(--cu-d-' + x.ton + ')' }, [
                e('div', { sinif: 'dp-yp-metin' }, [e('b', { metin: x.baslik }), e('div', { sinif: 'alt', metin: x.alt })]),
                x.eylem]));
            if (x.ek) kart.appendChild(x.ek);
        });
        kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Liste büro kayıtlarından hesaplanır; UYAP\'a istek gitmez. UYAP\'a giden düğmeler önce istek sayısını gösterir.' }));
        sayfa.appendChild(kart);
    }
    // Ne yapılacak: yapılacaklar listesi, dosyanın işleri, maaş haczi, iş listesi, borçlu sorguları.
    function dpYapilacak(sayfa, s) {
        const k = s.veri.kunye;
        const calisiyor = dosyaIsSuruyor(k.id);
        dpYapilacaklar(sayfa, s);
        sayfa.appendChild(e('section', { sinif: 'i-kart dp-kart' }, [e('h3', { metin: 'Dosyanın işleri' }),
            e('div', { sinif: 'i-eylem', stil: 'flex-wrap:wrap' }, [
                e('button', { sinif: 'i-d ana', type: 'button', metin: 'Dosyayı UYAP\'tan al', disabled: calisiyor,
                    title: 'Bu dosyanın bilgilerini UYAP\'tan büroya alır. Önce neyin alınacağı sorulur: taraflar, tebligatlar ve PTT, kesinleşme, haciz durumu (işveren / banka cevapları), hesap ve tahsilatlar, safahat, evrak listesi ve belgeler. Kesinleştirme talebi için ayrıca onayınız istenir.', onclick: function() { dosyaAlSor(k); } }),
                e('button', { sinif: 'i-d', type: 'button', metin: 'Yalnız tebligatları al', disabled: calisiyor, onclick: function() { dosyaGuncelle(k.id, { taraf: false, tebligat: true }); } }),
                dpMaliDugmesi(k, false),
                dpSafahatDugmesi(k, false)
            ]),
            ['talep', 'odeme', 'banka'].indexOf(d.dp.isKarti) < 0 ? dosyaIsKutusu(k.id) : null]));
        dpTalepKarti(sayfa, s);
        dpOdemeKarti(sayfa, s);
        dpMaasKarti(sayfa, s);
        dpIsListesi(sayfa);
        dpSorguKarti(sayfa, s);
    }
    // Borçlu sorguları (kartın Borçlular sekmesindeki düğmelerin aynısı; `sorguBolumu`). İlerleme yukarıdaki iş kutusunda,
    // sonuçlar "Ne oldu → Sorgu sonuçları"nda.
    function dpSorguKarti(sayfa, s) {
        const v = s.veri;
        const borclular = v.taraflar.filter(function(x) { return x.rol === 'borclu'; });
        const kart = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'sorgular' }, [e('h3', { metin: 'Borçlu sorguları' })]);
        if (!s.sorgu) kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Sorgu bilgisi okunuyor…' }));
        else if (!borclular.length) kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Dosyada borçlu yok ya da taraflar henüz UYAP\'tan alınmadı.' }));
        borclular.forEach(function(b) {
            const sb = s.sorgu ? sorguBolumu(v, b, true) : null;
            kart.appendChild(e('div', { sinif: 'dp-sorgu-borclu' }, [
                e('div', { sinif: 'dp-sorgu-ad' }, [e('b', { metin: b.ad }), b.kimlik ? e('span', { sinif: 'alt', metin: ' · ' + b.kimlik }) : null]),
                sb || e('div', { sinif: 'dp-not', metin: 'Bu borçlu için sorgu yapılamaz (UYAP\'ta artık görünmüyor ya da sorgu bilgisi yok).' })]));
        });
        kart.appendChild(e('div', { sinif: 'dp-not', metin: 'Sorgu sonuçları "Ne oldu → Sorgu sonuçları" bölümünde. Her düğmenin ipucunda sorgu hakkı yazar.' }));
        sayfa.appendChild(kart);
    }

    function panelCiz() {
        // Ara panel kaldırıldı (13.12.2026): yalnız dosya penceresi çizilir. Aşağıdaki eski panel kodu artık çalışmaz;
        // ayrı bir temizlikte silinecek.
        if (d.dp && d.dp.id === d.secili.id && !d.dp.kucuk) govde.appendChild(dpCiz(d.secili));
        if (d.secili) return;
        const s = d.secili, v = s.veri, k = v.kunye, t = v.takip;
        const panel = e('div', { sinif: 'i-panel' });
        const rozetler = [k.acik ? 'UYAP: Açık' : 'UYAP: ' + (k.durum || 'Kapalı'), 'İşlem: ' + k.islem_durumu_etiket];
        if (t.turu_ad) rozetler.push(t.turu_ad + (t.ornek_no ? ' · Örnek ' + t.ornek_no : ''));
        rozetler.push(k.talimat ? 'Talimat dosyası: kesinleşme yok' : t.kesinlesme_yok ? t.kesinlesme_yok
            : t.kesinlesme_suresi_gun ? 'Kesinleşme süresi ' + t.kesinlesme_suresi_gun + ' gün' : 'Kesinleşme süresi tanımlı değil');
        if (!k.talimat && t.itiraz_durdurur === false) rozetler.push('İtiraz takibi durdurmaz');
        // MTS (7155 s. K.): icra dairesine geçen dosyada yeni ödeme emri yoktur, kesinleşme MTS'deki tebliğe göredir.
        if (k.mts_kaynakli) rozetler.push('MTS\'den geldi: kesinleşme MTS ödeme emrine göre');
        if (k.mts_icraya_gecti) rozetler.push('MTS: icra takibine geçti (yeni esas dosyasında izlenir)');
        panel.appendChild(e('div', { sinif: 'p-bas' }, [
            e('div', { stil: 'display:flex;justify-content:space-between;gap:10px;align-items:flex-start' }, [
                e('div', {}, [e('h2', { metin: k.dosya_no }), e('div', { sinif: 'alt', metin: k.birim + (k.tur ? ' · ' + k.tur : '') + (k.acilis_tarihi ? ' · Açılış ' + gunMetni(k.acilis_tarihi) : '') })]),
                e('div', { stil: 'display:flex;gap:6px;flex-wrap:wrap;justify-content:flex-end' }, [
                    e('button', { sinif: 'i-d kucuk i-dp-ac', metin: 'Dosya penceresi', title: 'Dosyanın tam ekran penceresi: Nedir, Ne oldu, Ne yapılacak. UYAP\'a istek atmaz.',
                        onclick: function() { dpAc(k.id); } }),
                    e('button', { sinif: 'i-d kucuk ana i-dosya-guncelle', metin: 'Dosyayı UYAP\'tan al', disabled: dosyaIsSuruyor(k.id),
                        title: 'Bu dosyanın bilgilerini UYAP\'tan büroya alır. Önce neyin alınacağı sorulur: taraflar, tebligatlar ve PTT, kesinleşme, haciz durumu (işveren / banka cevapları), hesap ve tahsilatlar, safahat, evrak listesi ve belgeler. Kesinleştirme talebi için ayrıca onayınız istenir.',
                        onclick: function() { dosyaAlSor(k); } }),
                    e('button', { sinif: 'i-d kucuk i-dosya-teb', metin: 'Yalnız tebligatları al', disabled: dosyaIsSuruyor(k.id),
                        title: 'Yalnız bu dosyanın tebligatları UYAP\'tan alınır: evrak listesi, yeni tebligat belgeleri ve PTT durumu. Taraflar ve kesinleşme durumu alınmaz.',
                        onclick: function() { dosyaGuncelle(k.id, { taraf: false, tebligat: true }); } }),
                    e('button', { sinif: 'i-d kucuk', metin: 'UYAP\'ta aç', title: 'Dosyayı UYAP\'ta bulup kartını açar', onclick: function() { uyaptaAc(k.uyap); } }),
                    e('button', { sinif: 'i-d kucuk', metin: '✕', title: 'Paneli kapat', 'aria-label': 'Paneli kapat', onclick: function() { d.secili = null; aktifCiz(); } })
                ])
            ]),
            e('div', { sinif: 'i-rozet' }, rozetler.map(function(r) { return e('span', { metin: r }); })),
            dosyaIsKutusu(k.id)
        ]));
        // Haciz sekmesi: araç / taşınmaz kartları + bunlara bağlanmayan haciz adımları (29.11.2026).
        const hzAdim = ((s.haciz && s.haciz.varliklar) || []).concat(((s.haciz && s.haciz.zincirler) || []).filter(function(z) { return !(z.varliklar || []).length; }))
            .concat(maasIsverenleri(s.maas));
        // "Haciz" sekmesi seçiliyken adımı olmayan bir dosya açılırsa Borçlular gösterilir (seçim korunur).
        const panelSekme = d.panelSekme === 'haciz' && !hzAdim.length ? 'borclular' : d.panelSekme;
        panel.appendChild(e('div', { sinif: 'i-sekmeler p-sekmeler' }, [['borclular', 'Borçlular'], ['tebligat', 'Tebligatlar (' + v.tebligatlar.length + ')' + ((v.alinamayan || []).length ? ' · ' + v.alinamayan.length + ' alınamadı' : '')], hzAdim.length ? ['haciz', 'Haciz (' + hzAdim.length + ')'] : null, ['gecmis', 'Geçmiş'], ['belgeler', 'Belgeler'], ['kunye', 'Dosya']].filter(Boolean).map(function(x) {
                return e('button', { sinif: panelSekme === x[0] ? 'on' : '', metin: x[1], 'data-panel': x[0], onclick: function() { d.panelSekme = x[0]; aktifCiz(); } });
        })));
        const ic = e('div', { sinif: 'p-ic' });
        panel.appendChild(ic);
        if (panelSekme === 'borclular') borclularCiz(ic, v);
        else if (panelSekme === 'tebligat') tebligatlarCiz(ic, v);
        else if (panelSekme === 'haciz') hacizAdimlariCiz(ic, s.haciz, s.maas);
        else if (panelSekme === 'gecmis') gecmisCiz(ic, s.gecmis);
        else if (panelSekme === 'belgeler') belgelerCiz(ic, v);
        else kunyeCiz(ic, v);
        govde.appendChild(panel);
        if (d.dp && d.dp.id === k.id && !d.dp.kucuk) govde.appendChild(dpCiz(s));
    }

    // Panelden tek borçlu için toplu iş altyapısıyla (Mod::Mernis / Mod::YenidenTeblig). Süren toplu iş varsa başlatılmaz.
    async function panelUyapIsi(govde) {
        try {
            const aktif = await gtIstek('');
            if (aktif && GT_SON.indexOf(aktif.durum) < 0) { d.gt = aktif; bildir('Süren bir toplu işlem var; bitince yeniden deneyin.'); return false; }
            const t = await gtIstek('', govde);
            if (!t || t.mod !== govde.mod) { d.gt = t; bildir('Süren bir toplu işlem var; bitince yeniden deneyin.'); return false; }
            d.gt = t;
            d.gtAcik = true;
            gtYokla();
            bildir('Başladı; ilerleme yukarıdaki "Toplu işlem" kutusunda.');
            return true;
        } catch (x) { bildir(x.message, 'hata'); return false; }
    }
    function borcluMenusu(ev, v, b) {
        const m = b.mernis, yt = b.yeniden_talep;
        const gruplar = [[['Borçlu · ' + b.ad, null]]];
        const mer = [];
        if (b.teblig_kodu === 'iade' || m) {
            mer.push([m ? 'Mernis adresini yeniden sorgula (son: ' + m.zaman + ')' : 'Mernis adresini sorgula ve ilk tebligatla karşılaştır',
                function() { panelUyapIsi({ mod: 'mernis', dosyalar: [v.kunye.id], borclular: [b.bag], yeniden: true }); }]);
        } else {
            mer.push(['Mernis sorgusu: ödeme emri iade dönmemiş', null]);
        }
        gruplar.push(mer);
        if (yt && (yt.sonuc === 'gonderildi' || yt.sonuc === 'zaten')) {
            gruplar.push([['Yeniden tebliğ talebi: ' + (yt.sonuc === 'gonderildi' ? 'gönderildi ' : 'dosyada var ') + (yt.zaman || ''), null]]);
        } else if (m && m.talep_turu) {
            gruplar.push([['Yeniden tebliğ talebi gönder — ' + m.talep_turu + ' (≈ ' + sayi(m.tutar) + ' TL)…',
                function() { d.ytOnay = { dosya: v.kunye.id, bag: b.bag, ad: b.ad, m: m, anladim: false }; d.panelSekme = 'borclular'; aktifCiz(); }]]);
        } else {
            gruplar.push([[m ? 'Yeniden tebliğ: ' + m.etiket : 'Yeniden tebliğ: önce Mernis sorgusu gerekir', null]]);
        }
        sagMenu(ev, gruplar);
    }
    function ytOnayKutusu(v) {
        const o = d.ytOnay;
        if (!o || o.dosya !== v.kunye.id) return null;
        const kutu = e('div', { sinif: 'i-gt i-yt-onay', role: 'region', 'aria-label': 'Yeniden tebliğ talebi' }, [
            e('div', { stil: 'font-weight:600;margin-bottom:6px', metin: 'Yeniden tebliğ talebi — ' + o.ad }),
            e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: o.m.talep_turu + ', adres türü Mernis. ' + o.m.aciklama + '.' }),
            e('div', { sinif: 'i-gt-not', metin: 'Mernis adresi: ' + (o.m.adres || '—') }),
            e('div', { sinif: 'i-gt-not', metin: 'İlk tebligat adresi: ' + (o.m.teblig_adresi || '—') }),
            e('div', { sinif: 'i-gt-uyari', metin: 'ÜCRETLİDİR: ≈ ' + sayi(o.m.tutar) + ' TL e-Barobirlik kartından düşer; gönderilen talep geri alınamaz. Göndermeden hemen önce dosyada talep evrakı olup olmadığına bakılır.' }),
            e('label', { stil: 'display:flex;gap:6px;align-items:flex-start;cursor:pointer;margin-top:6px' }, [
                e('input', { type: 'checkbox', checked: o.anladim, 'aria-label': 'Ücretli olduğunu anladım', onchange: function(ev) { o.anladim = ev.target.checked; aktifCiz(); } }),
                'Ücretli olduğunu ve geri alınamayacağını anladım.']),
            e('div', { sinif: 'i-eylem' }, [
                e('button', { sinif: 'i-d kucuk ana', type: 'button', disabled: !o.anladim, metin: 'E-imzala ve gönder (≈ ' + sayi(o.m.tutar) + ' TL)',
                    onclick: async function() {
                        const tamam = await panelUyapIsi({ mod: 'yeniden_teblig', dosyalar: [o.dosya], borclular: [o.bag] });
                        if (tamam) { d.ytOnay = null; aktifCiz(); }
                    } }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { d.ytOnay = null; aktifCiz(); } })
            ])
        ]);
        return kutu;
    }

    function borclularCiz(ic, v) {
        const borclular = v.taraflar.filter(function(x) { return x.rol === 'borclu'; });
        const digerleri = v.taraflar.filter(function(x) { return x.rol !== 'borclu'; });
        const ytKutu = ytOnayKutusu(v);
        if (ytKutu) ic.appendChild(ytKutu);
        if (!borclular.length) ic.appendChild(e('div', { sinif: 'i-bilgi', metin: 'Bu dosyanın tarafları henüz alınmamış. Üstteki "Dosyayı UYAP\'tan al" ile alınır.' }));
        borclular.forEach(function(b) {
            const adim = SIRA.indexOf(b.asama);
            const sonuc = { iade: 5, itiraz: 6, durduruldu: 6 }[b.asama];
            const dolu = adim >= 0 ? adim + 1 : (sonuc || 0);
            const tarih = e('input', { type: 'date', value: b.itiraz_tarihi || '' });
            const elle = e('select', { 'aria-label': 'Özel durum', title: 'Özel durum: seçilirse program bu borçlunun kesinleşmesini kendiliğinden değiştirmez' }, [
                ['', 'Özel durum yok'], ['konkordato', 'Konkordato'], ['vefat', 'Vefat'], ['vasi', 'Vasi'], ['tehiri_icra', 'Tehir-i İcra']
            ].map(function(o) { const op = e('option', { value: o[0], metin: o[1] }); if (b.kesinlesme_durumu === o[0]) op.selected = true; return op; }));
            if (['konkordato', 'vefat', 'vasi', 'tehiri_icra'].indexOf(b.kesinlesme_durumu) < 0) elle.value = '';
            elle.addEventListener('change', async function() {
                try { await istek('kesinlesme_elle', { bag: b.bag, durum: elle.value }); bildir('Kaydedildi.', 'tamam'); seciliyiTazele(); }
                catch (x) { bildir(x.message, 'hata'); }
            });
            // Elle kesinleşme günü (UYAP'ta görülen): gün gelmişse Kesinleşti, gelmemişse o güne Kesinleşme Bekliyor; hesap ezmez.
            const kesGun = e('input', { type: 'date', value: b.kesinlesme_elle_tarihi || '', 'aria-label': 'Kesinleşme günü' });
            const kesKaydet = async function(gun) {
                try {
                    const r = await istek('kesinlesme_tarihi', { bag: b.bag, tarih: gun || null });
                    const m = (r && r.kesinlesme) || '';
                    bildir(gun && m.indexOf('Kesinle') < 0 ? 'Gün kaydedildi ama itiraz / durdurma önce geliyor: ' + (m || '—') : 'Kaydedildi' + (m ? ': ' + m : '.'));
                    seciliyiTazele();
                } catch (x) { bildir(x.message, 'hata'); }
            };
            const kesSatiri = e('div', { sinif: 'i-eylem' }, [
                e('label', { sinif: 'alt', stil: 'display:inline-flex;gap:6px;align-items:center' }, ['Kesinleşme günü', kesGun]),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kesinleşmeyi kaydet',
                    title: 'UYAP\'ta gördüğünüz kesinleşme günü. Gün geldiyse "Kesinleşti" olur; program bunu kendiliğinden değiştirmez.',
                    onclick: function() { if (!kesGun.value) { bildir('Önce kesinleşme gününü seçin.'); return; } kesKaydet(kesGun.value); } }),
                b.kesinlesme_elle_tarihi ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Elle girilen günü sil',
                    title: 'Elle girilen günü siler; kesinleşme yeniden tebligatlardan hesaplanır.', onclick: function() { kesKaydet(null); } }) : null
            ]);
            const itirazDugme = e('button', { sinif: 'i-d kucuk', metin: b.itiraz ? 'İtirazı kaldır' : 'İtiraz edildi olarak kaydet',
                onclick: async function() {
                    try { await istek('itiraz', { bag: b.bag, edildi: !b.itiraz, tarih: tarih.value || null }); bildir('Kaydedildi.', 'tamam'); seciliyiTazele(); }
                    catch (x) { bildir(x.message, 'hata'); }
                } });
            const mernisDugme = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Mernis / yeniden tebliğ ▾', 'aria-haspopup': 'menu',
                title: 'İade dönen ödeme emri için Mernis adresini sorgular ve ilk tebligat adresiyle karşılaştırır; sonuca göre yeniden tebliğ talebi (ücretli) gönderilebilir. Karta sağ tıklamakla aynıdır.',
                onclick: function(ev) {
                    const r = ev.currentTarget.getBoundingClientRect();
                    borcluMenusu({ clientX: r.left, clientY: r.bottom, preventDefault: function() {}, stopPropagation: function() {} }, v, b);
                } });
            const kart = e('div', { sinif: 'i-kart i-borclu' }, [
                e('div', { sinif: 'b' }, [
                    e('div', {}, [e('div', { sinif: 'ad', metin: b.ad }), e('div', { sinif: 'alt', metin: 'Borçlu' + (b.kimlik ? ' · ' + b.kimlik : '') }),
                                  b.uyapta_gorulmedi ? e('div', { sinif: 'uyari', metin: 'UYAP\'ın taraf listesinde artık görünmüyor' }) : null]),
                    chip(b.asama, null)
                ]),
                e('div', { sinif: 'i-ilerleme', title: 'Takip süreci' }, [0, 1, 2, 3, 4, 5, 6].map(function(i) { return e('i', { sinif: i < dolu ? 'd' : '' }); })),
                e('div', { sinif: 'sat' }, [e('span', { metin: 'Takip aşaması' }), e('b', { metin: b.asama_metni || '—' })]),
                e('div', { sinif: 'sat' }, [e('span', { metin: 'Tebliğ' }), e('b', { metin: b.tebligat || '—' })]),
                e('div', { sinif: 'sat' }, [e('span', { metin: 'Kesinleşme' }), e('b', { metin: v.kunye.talimat ? 'Talimat dosyasında kesinleşme yok' : (b.kesinlesme || '—') })]),
                b.mernis ? e('div', { sinif: 'sat', title: b.mernis.aciklama }, [e('span', { metin: 'Mernis' }), e('b', { metin: b.mernis.etiket })]) : null,
                b.mernis ? e('div', { sinif: 'alt', metin: 'Mernis adresi: ' + (b.mernis.adres || '—') }) : null,
                b.mernis ? e('div', { sinif: 'alt', metin: 'İlk tebligat adresi: ' + (b.mernis.teblig_adresi || '—') }) : null,
                b.yeniden_talep ? e('div', { sinif: 'sat', title: b.yeniden_talep.mesaj || '' }, [e('span', { metin: 'Yeniden tebliğ' }),
                    e('b', { metin: ({ gonderildi: 'Talep gönderildi', zaten: 'Dosyada talep var', hata: 'Gönderilemedi' }[b.yeniden_talep.sonuc] || b.yeniden_talep.sonuc) + (b.yeniden_talep.zaman ? ' · ' + b.yeniden_talep.zaman : '') })]) : null,
                // Talimat dosyasında itiraz / kesinleşme işaretleri anlamsız: yalnız elle değer (vefat vb.) kalır.
                v.kunye.talimat ? null : kesSatiri,
                e('div', { sinif: 'i-eylem' }, v.kunye.talimat ? [elle] : [b.itiraz ? null : e('label', { sinif: 'alt', stil: 'display:inline-flex;gap:6px;align-items:center' }, ['İtiraz günü', tarih]), itirazDugme, elle, mernisDugme])
            ]);
            const sb = sorguBolumu(v, b);
            if (sb) kart.appendChild(sb);
            if (!v.kunye.talimat) kart.addEventListener('contextmenu', function(ev) { borcluMenusu(ev, v, b); });
            ic.appendChild(kart);
        });
        if (digerleri.length) {
            ic.appendChild(e('div', { sinif: 'bolum', metin: 'Diğer taraflar' }));
            digerleri.forEach(function(x) {
                ic.appendChild(e('div', { sinif: 'i-kart' }, [e('div', { sinif: 'ad', metin: x.ad }),
                    e('div', { sinif: 'alt', metin: x.rol_etiket + (x.vekiller ? ' · Vekil: ' + x.vekiller : '') })]));
            });
        }
    }

    // ── Borçlu sorguları (28.11.2026; sunucu: src/borclu_sorgu.rs) ──
    // Borçlunun işlem durumu (pasif / beklemede borçlu sorguya ve hacze girmez), "Banka sorgula" ve son sonuç. Sorgu tek
    // dosya işiyle gider: önce takibi kesinleşen borçlular ve kalan hak okunur; hak 0 ise durulur (ücretli sorgu yok).
    const SORGU_DURUM = { var: 'sonuç var', yok: 'kayıt yok', hata: 'hata', reddedildi: 'UYAP reddetti' };
    // `yalnizIslem`: dosya penceresinin "Ne yapılacak" sekmesi; düğmeler aynı, son sonuçlar "Ne oldu"da gösterilir.
    // yalnizIslem: true → yalnız düğmeler (dosya penceresi → Ne yapılacak); 'sonuc' → yalnız sonuçların tamamı (dosya
    // penceresi → Ne oldu → Sorgu sonuçları; 1.12.2026, kullanıcı: "UYAP'tan alınan veri eksiksiz ama düzgün formatta").
    function sorguBolumu(v, b, yalnizIslem) {
        const sg = d.secili && d.secili.sorgu;
        if (!sg) return null;
        const s = (sg.borclular || []).find(function(x) { return x.bag === b.bag; });
        if (!s) return null;
        const yalnizSonuc = yalnizIslem === 'sonuc';
        const bolum = e('div', { sinif: 'i-sorgu', stil: yalnizSonuc ? '' : 'margin-top:8px;padding-top:8px;border-top:1px solid var(--i-kenar)' });
        const durumSec = e('select', { 'aria-label': 'Borçlunun işlem durumu', title: 'Pasif ya da beklemedeki borçlu sorguya ve haciz işlemlerine katılmaz' },
            [['aktif', 'Aktif'], ['pasif', 'Pasif'], ['beklemede', 'Beklemede']].map(function(o) {
                const op = e('option', { value: o[0], metin: o[1] });
                if (s.islem_durumu === o[0]) op.selected = true;
                return op;
            }));
        durumSec.addEventListener('change', async function() {
            try { await istek('borclu_islem_durumu', { bag: b.bag, durum: durumSec.value }); bildir('Borçlunun işlem durumu kaydedildi.'); seciliyiTazele(); }
            catch (x) { bildir(x.message, 'hata'); durumSec.value = s.islem_durumu; }
        });
        const dosyaAktif = sg.dosya_islem_durumu === 'aktif', borcluAktif = s.islem_durumu === 'aktif';
        const kapali = !dosyaAktif || !borcluAktif || v.kunye.talimat || dosyaIsSuruyor(v.kunye.id);
        const neden = !dosyaAktif ? 'Dosya aktif değil: sorgu yapılmaz' : !borcluAktif ? 'Borçlu aktif değil: sorgu yapılmaz'
            : v.kunye.talimat ? 'Talimat dosyasında borçlu sorgusu yapılmaz' : '';
        const SORGU_ADI = { banka: 'Banka', arac: 'Araç', tapu: 'Tapu', sgk: 'SGK', sgk_haciz: 'SGK Haciz', posta_ceki: 'Posta Çeki', firma: 'Firma', mernis: 'Mernis adresi', icra_dosyasi: 'İcra Dosyası' };
        const ACIKLAMA = { banka: 'Aktif hesabı olan bankalar (1 sorgu hakkı).', arac: 'Araçlar, mahrumiyetler, otopark ve açık plaka (1 sorgu hakkı).',
            tapu: 'Taşınmazlar, hisseler ve takyidat (taşınmaz bulunursa 1 sorgu hakkı).',
            sgk_haciz: 'Haczedilebilir SGK kayıt türleri; talep eklenebilenler işaretlenir (1 sorgu hakkı).',
            posta_ceki: 'PTT posta çeki hesabı (sonuç çıkmasa da 1 sorgu hakkı).',
            firma: 'Borçlunun ortağı ya da yetkilisi olduğu şirketler (sonuç çıkmasa da 1 sorgu hakkı düşebilir).',
            mernis: 'Yalnız Mernis adresini getirir (21/2 karşılaştırmasının sonucu korunur). İlk tebligat adresiyle karşılaştırmak için: "Mernis / yeniden tebliğ ▾".',
            icra_dosyasi: 'Borçlunun ALACAKLI olduğu icra / talimat dosyaları (haczedilebilir alacakları); yalnız alacaklı vekili olduğumuz dosyada; 1 sorgu hakkı.' };
        // Kurum borçluda İcra Dosyası sorgusu il ister (kişi borçluda bütün daireler aranır).
        const IL_ADLARI = ['Adana', 'Adıyaman', 'Afyonkarahisar', 'Ağrı', 'Amasya', 'Ankara', 'Antalya', 'Artvin', 'Aydın', 'Balıkesir', 'Bilecik', 'Bingöl', 'Bitlis', 'Bolu', 'Burdur', 'Bursa', 'Çanakkale', 'Çankırı', 'Çorum', 'Denizli', 'Diyarbakır', 'Edirne', 'Elazığ', 'Erzincan', 'Erzurum', 'Eskişehir', 'Gaziantep', 'Giresun', 'Gümüşhane', 'Hakkari', 'Hatay', 'Isparta', 'Mersin', 'İstanbul', 'İzmir', 'Kars', 'Kastamonu', 'Kayseri', 'Kırklareli', 'Kırşehir', 'Kocaeli', 'Konya', 'Kütahya', 'Malatya', 'Manisa', 'Kahramanmaraş', 'Mardin', 'Muğla', 'Muş', 'Nevşehir', 'Niğde', 'Ordu', 'Rize', 'Sakarya', 'Samsun', 'Siirt', 'Sinop', 'Sivas', 'Tekirdağ', 'Tokat', 'Trabzon', 'Tunceli', 'Şanlıurfa', 'Uşak', 'Van', 'Yozgat', 'Zonguldak', 'Aksaray', 'Bayburt', 'Karaman', 'Kırıkkale', 'Batman', 'Şırnak', 'Bartın', 'Ardahan', 'Iğdır', 'Yalova', 'Karabük', 'Kilis', 'Osmaniye', 'Düzce'];
        const ilSec = s.kurum ? e('select', { 'aria-label': 'İcra Dosyası sorgusu için il', title: 'Kurum borçluda UYAP il ister' },
            [e('option', { value: '', metin: 'İl seçin' })].concat(IL_ADLARI.map(function(ad, i) { return e('option', { value: String(i + 1), metin: ad }); }))) : null;
        const dugme = function(tur) {
            const son = (s.son || {})[tur];
            let tekrar = false;
            const x = e('button', { sinif: 'i-d kucuk', type: 'button', metin: SORGU_ADI[tur] + ' sorgula', disabled: kapali, title: neden || ACIKLAMA[tur] });
            x.addEventListener('click', function() {
                if (tur !== 'sgk' && son && son.bugun && (son.durum === 'var' || son.durum === 'yok') && !tekrar) {
                    tekrar = true;
                    x.textContent = SORGU_ADI[tur] + ': bugün sorgulandı — yine de sor';
                    x.classList.add('tehlike');
                    return;
                }
                const sorgu = { borclular: [b.bag], turler: [tur], tekrar: tekrar };
                if (tur === 'icra_dosyasi' && ilSec) {
                    if (!ilSec.value) { bildir('Kurum borçluda İcra Dosyası sorgusu için il seçin.'); ilSec.focus(); return; }
                    sorgu.il = parseInt(ilSec.value, 10);
                }
                dosyaGuncelle(v.kunye.id, { taraf: false, tebligat: false, ptt: false, kesinlesme: false, sorgu: sorgu });
            });
            return x;
        };
        // SGK sorgusu: 7 alt sorgu (hak düşürmez; her biri ayrı istek ve süre) — kullanıcı seçer, seçim hatırlanır.
        const sgkSecim = (function() { try { const x = JSON.parse(localStorage.getItem('cu-sgk-alt') || 'null'); return Array.isArray(x) ? x : null; } catch (y) { return null; } })();
        const altlar = sg.sgk_altlari || [];
        const kutu = e('div', { sinif: 'i-sgk-secim', stil: 'display:none;margin:6px 0;padding:8px;border:1px solid var(--i-kenar);border-radius:6px' });
        const kutular = altlar.map(function(a) {
            const k = e('input', { type: 'checkbox', value: a.kod });
            k.checked = sgkSecim ? sgkSecim.indexOf(a.kod) >= 0 : true;
            return k;
        });
        const sayac = e('span', { sinif: 'alt' });
        const sayacYaz = function() {
            const n = kutular.filter(function(k) { return k.checked; }).length;
            sayac.textContent = n ? n + ' alt sorgu · ' + (n + 3) + ' istek (kesinleşme ve kalan hak dahil) · sorgu hakkı düşmez' : 'Alt sorgu seçin';
        };
        const tumu = e('input', { type: 'checkbox' });
        tumu.checked = kutular.every(function(k) { return k.checked; });
        tumu.addEventListener('change', function() { kutular.forEach(function(k) { k.checked = tumu.checked; }); sayacYaz(); });
        kutular.forEach(function(k) { k.addEventListener('change', function() { tumu.checked = kutular.every(function(x) { return x.checked; }); sayacYaz(); }); });
        sayacYaz();
        const sgkBaslat = e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'SGK sorgusunu başlat', onclick: function() {
            const secilen = kutular.filter(function(k) { return k.checked; }).map(function(k) { return k.value; });
            if (!secilen.length) { bildir('En az bir SGK alt sorgusu seçin.'); return; }
            try { localStorage.setItem('cu-sgk-alt', JSON.stringify(secilen)); } catch (y) {}
            dosyaGuncelle(v.kunye.id, { taraf: false, tebligat: false, ptt: false, kesinlesme: false,
                sorgu: { borclular: [b.bag], turler: ['sgk'], sgk_alt: secilen } });
        } });
        kutu.appendChild(e('label', { stil: 'display:flex;gap:6px;align-items:center;font-weight:600' }, [tumu, 'Tümü']));
        altlar.forEach(function(a, i) { kutu.appendChild(e('label', { stil: 'display:flex;gap:6px;align-items:center' }, [kutular[i], a.ad])); });
        kutu.appendChild(e('div', { stil: 'display:flex;gap:8px;align-items:center;margin-top:6px;flex-wrap:wrap' }, [sgkBaslat, sayac]));
        const sgkAc = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'SGK sorgula ▾', disabled: kapali, 'aria-expanded': 'false',
            title: neden || 'SGK alt sorgularından seçin (çalışma, emeklilik, Bağkur, iş yeri); sorgu hakkı düşmez.' });
        sgkAc.addEventListener('click', function() {
            const acik = kutu.style.display !== 'none';
            kutu.style.display = acik ? 'none' : 'block';
            sgkAc.setAttribute('aria-expanded', acik ? 'false' : 'true');
        });
        if (!yalnizSonuc) {
            bolum.appendChild(e('div', { sinif: 'i-eylem', stil: 'align-items:center;flex-wrap:wrap' }, [
                e('label', { sinif: 'alt', stil: 'display:inline-flex;gap:6px;align-items:center' }, ['Borçlunun işlem durumu', durumSec]),
                dugme('banka'), dugme('arac'), dugme('tapu'), sgkAc, dugme('sgk_haciz'), dugme('posta_ceki'), dugme('firma'), dugme('mernis'), dugme('icra_dosyasi'), ilSec]));
            bolum.appendChild(kutu);
            if (!borcluAktif) bolum.appendChild(e('div', { sinif: 'alt', metin: 'Bu borçlu sorgu ve haciz işlemlerine katılmaz.' }));
            else if (!dosyaAktif) bolum.appendChild(e('div', { sinif: 'alt', metin: 'Dosya aktif olmadığı için sorgu yapılmaz.' }));
        }
        if (yalnizIslem === true) return bolum;
        if (yalnizSonuc && !Object.keys(s.son || {}).length && !(s.alacakli_dosyalar || []).length && !(s.sirketler || []).length && !(s.isverenler || []).length) {
            bolum.appendChild(e('div', { sinif: 'alt', metin: 'Bu borçlu henüz sorgulanmamış.' }));
            return bolum;
        }
        ['banka', 'arac', 'tapu', 'sgk', 'sgk_haciz', 'posta_ceki', 'firma', 'mernis', 'icra_dosyasi'].forEach(function(tur) {
            const son = (s.son || {})[tur];
            if (!son) return;
            const hak = son.kalan_once != null ? ' · kalan hak ' + son.kalan_once + '→' + (son.kalan_sonra != null ? son.kalan_sonra : '?') : '';
            const adet = tur === 'banka' ? (son.bankalar || []).length + ' banka' : tur === 'arac' ? (son.araclar || []).length + ' araç'
                : tur === 'tapu' ? (son.tasinmazlar || []).length + ' taşınmaz'
                : tur === 'sgk' ? (son.altlar || []).filter(function(a) { return a.durum === 'var'; }).length + ' / ' + (son.altlar || []).length + ' alt sorguda kayıt'
                : tur === 'firma' ? (son.sirketler || []).length + ' şirket'
                : tur === 'mernis' ? (son.adres || 'adres yok')
                : tur === 'icra_dosyasi' ? (son.dosyalar || []).length + ' dosya'
                : tur === 'posta_ceki' ? ((son.hesaplar || []).some(function(h) { return !h.bos; })
                    ? (son.hesaplar || []).filter(function(h) { return !h.bos; }).length + ' hesap' : 'kayıt var, hesap bilgisi boş')
                : (son.kayitlar || []).length + ' kayıt türü';
            bolum.appendChild(e('div', { sinif: 'sat' }, [e('span', { metin: SORGU_ADI[tur] + ' sorgusu' }),
                e('b', { metin: son.zaman + ' · ' + (son.durum === 'var' ? adet : (SORGU_DURUM[son.durum] || son.durum)) + hak })]));
            if (son.hata && son.durum !== 'var') bolum.appendChild(e('div', { sinif: 'alt', metin: son.hata }));
            if (tur === 'banka') bolum.appendChild(bankaSonucu(son));
            // Dosya penceresinde (yalnizSonuc) ikiden çok mal varsa her malın kartı kapalı başlar; başlıkta kimliği görünür.
            const maller = tur === 'arac' ? (son.araclar || []) : tur === 'tapu' ? (son.tasinmazlar || []) : [];
            maller.forEach(function(x) {
                const kart = tur === 'arac' ? aracKarti(x) : tasinmazKarti(x);
                if (!yalnizSonuc) { bolum.appendChild(kart); return; }
                const ozet = tur === 'arac' ? [x.cins, (x.otopark || []).length ? x.otopark.length + ' otopark kaydı' : ''].filter(Boolean).join(' · ')
                    : [x.nitelik, (x.hisseler || []).length ? x.hisseler.length + ' pay' : ''].filter(Boolean).join(' · ');
                bolum.appendChild(katla(kart, 's:' + b.bag + ':' + tur + ':' + (x.id || x.plaka || x.plaka_maskeli || (x.ada + '/' + x.parsel)), maller.length <= 2, ozet));
            });
            if ((tur === 'arac' && (son.araclar || []).length) || (tur === 'tapu' && (son.tasinmazlar || []).length)) {
                bolum.appendChild(e('div', { sinif: 'alt', stil: 'margin-top:4px' }, ['Haciz durumu, sıramız, ' + (tur === 'arac' ? 'mahrumiyetler' : 'takyidat') + ' ve haciz geçmişi: ',
                    yalnizSonuc
                        ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Haciz bölümü', onclick: function() {
                            const h = document.querySelector('#cu-dp [data-bolum="haciz"]');
                            if (h) { h.open = true; h.scrollIntoView({ block: 'start', behavior: 'smooth' }); } } })
                        : e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Haciz sekmesi', onclick: function() { d.panelSekme = 'haciz'; aktifCiz(); } })]));
            }
            if (tur === 'sgk') bolum.appendChild(sgkSonucu(son));
            if (tur === 'icra_dosyasi' && (son.dosyalar || []).length && yalnizSonuc && d.dp && v.kunye) bolum.appendChild(dpAlacakPlani(v, b, son));
            else if (tur === 'icra_dosyasi' && (son.dosyalar || []).length) bolum.appendChild(e('details', {}, [e('summary', { metin: 'Alacaklı olduğu dosyalar (' + son.dosyalar.length + ')' })]
                .concat(son.dosyalar.map(function(f) {
                    return e('div', { sinif: 'alt', metin: [f.birim + ' ' + f.dosya_no, f.tur, f.durum, f.acilis ? 'açılış ' + f.acilis : '', f.takip_yolu,
                        f.dayanak_belge ? 'talepte dayanak belge gerekir' : ''].filter(Boolean).join(' · ') });
                }))));
            if (tur === 'firma') (son.sirketler || []).forEach(function(f) {
                const roller = (f.roller || []).map(function(r) {
                    return (r.tur === 'ORTAK' ? 'Ortak' : r.tur === 'TEMSILCI' ? 'Temsilci' : r.tur) + (r.ortaklik_turu ? ' (' + r.ortaklik_turu + ')' : '')
                        + (r.baslangic ? ' ' + r.baslangic + '’ten' : '') + (r.bitis ? ' ' + r.bitis + '’e kadar' : '') + (r.yetki ? ', yetki: ' + r.yetki : '')
                        + (r.aktif && r.aktif !== 'Aktif' ? ' — ' + r.aktif : '');
                });
                bolum.appendChild(e('div', { sinif: 'alt', stil: 'margin-left:12px' }, ['• ', e('b', { metin: f.unvan }),
                    (f.mersis ? ' · MERSİS ' + f.mersis : '') + (f.tescil ? ' · ' + f.tescil : '') + ' — ' + roller.join('; ')]));
            });
            if (tur === 'posta_ceki') (son.hesaplar || []).filter(function(h) { return !h.bos; }).forEach(function(h) {
                bolum.appendChild(e('div', { sinif: 'alt', stil: 'margin-left:12px' }, ['• ' + [h.sube ? 'Şube ' + h.sube : '',
                    h.bakiye != null ? 'bakiye ' + h.bakiye.toLocaleString('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' TL' : ''].filter(Boolean).join(' · ')]));
                if (h.haciz_koyan || h.haciz_tutar) bolum.appendChild(e('div', { sinif: 'alt', stil: 'margin-left:12px;color:#a15c00' },
                    ['Hesapta haciz var: ' + [h.haciz_koyan, h.haciz_tarihi, h.haciz_tutar != null ? h.haciz_tutar.toLocaleString('tr-TR') + ' TL' : ''].filter(Boolean).join(' · ')]));
            });
            if (tur === 'sgk_haciz') bolum.appendChild(e('div', { stil: 'display:flex;flex-wrap:wrap;gap:4px;margin-top:4px' }, (son.kayitlar || []).map(function(k) {
                return e('span', { sinif: 'chip', stil: '--r:' + (k.talep ? '#2f7a52' : '#8a877e'),
                    title: k.talep ? 'UYAP bu tür için SGK haciz talebine izin veriyor' : 'Bu tür için talep eklenemiyor', metin: k.tur + (k.talep ? ' · talep eklenebilir' : '') });
            })));
        });
        if ((s.alacakli_dosyalar || []).length) {
            bolum.appendChild(e('details', { stil: 'margin-top:6px' }, [e('summary', { metin: 'Alacaklı olduğu dosyalar (' + s.alacakli_dosyalar.length + ') — bütün dosyalardaki sorgulardan' })]
                .concat(s.alacakli_dosyalar.map(function(f) {
                    return e('div', { sinif: 'alt', metin: [f.birim + ' ' + f.dosya_no, f.tur, f.durum, f.acilis ? 'açılış ' + f.acilis : '', 'son görülme ' + f.son_gorulme].filter(Boolean).join(' · ') });
                }))));
        }
        if ((s.sirketler || []).length) {
            bolum.appendChild(e('details', { stil: 'margin-top:6px' }, [e('summary', { metin: 'Şirketler (' + s.sirketler.length + ') — bütün dosyalardaki firma sorgularından' })]
                .concat(s.sirketler.map(function(x) {
                    return e('div', { sinif: 'alt', metin: [x.unvan, x.mersis ? 'MERSİS ' + x.mersis : '', x.roller, x.ortak ? 'ortak (pay haczi mümkün)' : 'ortak değil',
                        x.baslangic ? x.baslangic + '’ten' : '', x.devam === false ? 'görevi / ortaklığı sona ermiş kayıt var' : '', 'son görülme ' + x.son_gorulme].filter(Boolean).join(' · ') });
                }))));
        }
        if ((s.isverenler || []).length) {
            bolum.appendChild(e('details', { stil: 'margin-top:6px' }, [e('summary', { metin: 'İşverenler (' + s.isverenler.length + ') — bütün dosyalardaki SGK sorgularından' })]
                .concat(s.isverenler.map(function(x) {
                    return e('div', { sinif: 'alt', metin: [x.unvan, x.vergi ? 'VKN ' + x.vergi : '', x.kapsam === '4C' ? 'kamu' : '4/A',
                        x.araci === 'Alt İşveren' && x.asil_isveren ? 'alt işveren; asıl işveren ' + x.asil_isveren : '',
                        x.giris ? 'giriş ' + x.giris : '', x.cikis ? 'çıkış ' + x.cikis : '', x.donem ? 'dönem ' + x.donem : '',
                        'son görülme ' + x.son_gorulme].filter(Boolean).join(' · ') });
                }))));
        }
        return bolum;
    }
    // SGK alt sorgularının sonuçları: her alt sorgu ayrı (kaynaklar arası tutarsızlıkta veriler birleştirilmez).
    function sgkSonucu(son) {
        const kap = e('div', { stil: 'margin-top:4px' });
        (son.altlar || []).forEach(function(a) {
            const satir = e('div', { sinif: 'alt', stil: 'margin:2px 0' }, [e('b', { metin: a.ad + ': ' }),
                a.durum === 'var' ? 'kayıt var' : a.durum === 'yok' ? (a.mesaj || 'kayıt yok') : (SORGU_DURUM[a.durum] || a.durum) + (a.mesaj ? ' — ' + a.mesaj : '')]);
            kap.appendChild(satir);
            (a.kayitlar || []).forEach(function(k) {
                let metin = '';
                if (a.alt === 'ssk_calisan') metin = [k.isyeri, k.vergi ? 'VKN ' + k.vergi : '', k.araci, k.asil_isveren ? 'asıl işveren ' + k.asil_isveren : '',
                    k.son_giris ? 'giriş ' + k.son_giris : '', k.cikis ? 'çıkış ' + k.cikis : '', k.donem ? 'dönem ' + k.donem : '', k.sicil ? 'sicil ' + k.sicil : ''].filter(Boolean).join(' · ');
                else if (a.alt === 'kamu_calisan') metin = [k.kurum, [k.kurum_il, k.kurum_ilce].filter(Boolean).join('/'), k.unvan, k.son_giris ? 'başlama ' + k.son_giris : '',
                    k.durum_kapsami, k.durum_aciklamasi].filter(Boolean).join(' · ');
                else if (/emekli/.test(a.alt)) metin = [k.aylik_turu, k.banka, k.sube, k.baslangic ? 'başlangıç ' + k.baslangic : '', k.pay ? 'pay ' + k.pay + '/' + k.payda : '',
                    k.aylik != null ? 'aylık ' + k.aylik.toLocaleString('tr-TR') + ' TL' : '', k.toplam != null ? 'toplam ' + k.toplam.toLocaleString('tr-TR') + ' TL' : '',
                    k.durum, k.sicil ? 'sicil ' + k.sicil : '', k.tahsis ? 'tahsis ' + k.tahsis : ''].filter(Boolean).join(' · ');
                else if (a.alt === 'bagkur_calisan') metin = ['Bağkur no ' + k.bag_no, k.tescil ? 'tescil ' + k.tescil : '', k.terk ? 'terk ' + k.terk + (k.terk_aciklama ? ' (' + k.terk_aciklama + ')' : '') : 'terk yok',
                    [k.il, k.ilce].filter(Boolean).join('/')].filter(Boolean).join(' · ');
                else if (a.alt === 'isyeri') metin = [k.unvan, k.mahiyet, k.adres, 'sıra no ' + k.sira_no,
                    (k.yoneticiler || []).map(function(y) { return y.ad + (y.gorev ? ' (' + y.gorev + ')' : ''); }).join(', ')].filter(Boolean).join(' · ');
                kap.appendChild(e('div', { sinif: 'alt', stil: 'margin-left:12px' }, ['• ' + metin]));
            });
        });
        return kap;
    }
    function bankaSonucu(son) {
        const bankalar = son.bankalar || [];
        return e('div', { stil: 'display:flex;flex-wrap:wrap;gap:4px;margin-top:4px' }, bankalar.map(function(k) {
            const yok = k.rehber === 'listede_yok';
            return e('span', { sinif: 'chip', stil: '--r:' + (yok ? '#b84444' : '#4f6fa8'),
                title: (k.uyap_adi ? 'UYAP haciz listesinde: ' + k.uyap_adi : yok ? 'UYAP\'ın banka haczi listesinde yok: bu bankaya UYAP üzerinden haciz gönderilemez' : 'UYAP haciz listesindeki karşılığı henüz belli değil (Ayarlar → Haciz talepleri)')
                    + (k.eft != null ? '\nEFT kodu: ' + k.eft : ''),
                metin: k.ad + (yok ? ' ⚠' : '') });
        }));
    }
    // Haciz sırası etiketi (araç / hisse ortak).
    function siraEtiketleri(x, ek) {
        const et = [];
        const c = function(metin, renk, ipucu) { et.push(e('span', { sinif: 'chip', stil: '--r:' + renk, title: ipucu || '', metin: metin })); };
        if (x.sira != null) c('Haciz sıramız ' + x.sira, '#2d4596', 'Haczimiz ' + (x.bizim_haciz || '') + '. Önümüzde: geçerli kamu / icra / ihtiyati haciz ve rehinler.');
        else if (x.bizim_dustu) c('Haczimiz düşmüş', '#b84444', 'Haczimiz bir yılı geçmiş (' + (x.bizim_haciz || '') + ').');
        else c('Haczimiz yok', '#8a877e');
        if (x.kamu) c('Kamu haczi ' + x.kamu, '#7a4fa8', 'Kamu hacizleri düşmez.');
        if (x.kamu_aday) c('Kamu haczi olabilir ' + x.kamu_aday, '#a15c00', 'Kurum kararı bekleniyor; şimdilik icra haczi gibi sayıldı.');
        if (x.rehin) c('Rehin ' + x.rehin, '#7a4fa8', 'Rehin düşmez.');
        if (x.ipotek) c('İpotek ' + x.ipotek, '#7a4fa8', 'İpotek düşmez.');
        if (x.ihtiyati) c('İhtiyati haciz ' + x.ihtiyati, '#5a6b7a', 'Kesin hacze dönüşme tarihi bilinmediği için düşmemiş sayıldı.');
        c('Geçerli icra haczi ' + (x.icra_gecerli || 0) + (x.icra_dusmus ? ' (düşmüş ' + x.icra_dusmus + ')' : ''), '#4f6fa8', 'İşlendiği günün bir yıl sonrasındaki gün dahil geçerli.');
        if (x.yakalama) c('Yakalama var', '#a15c00', 'Satış başlamış: aynı dosyanın haczi düşmez.');
        (ek || []).forEach(function(z) { if (z) c(z[0], z[1], z[2]); });
        if (x.bagli) c('Bağlı dosyamızda şerh var', '#2f7a52', 'Şerhlerden biri bağlı dosyamızdan (satış orada yürür).');
        return e('div', { stil: 'display:flex;flex-wrap:wrap;gap:4px;margin:4px 0' }, et);
    }
    const SINIF_ADI = { kamu: 'Kamu haczi', kamu_aday: 'Kamu haczi olabilir', icra: 'İcra haczi', ihtiyati: 'İhtiyati haciz', rehin: 'Rehin / ipotek',
        yakalama: 'Yakalama', tedbir: 'Tedbir', kamulastirma: 'Kamulaştırma', beyan: 'Beyan', diger: 'Diğer' };
    function serhDurumu(r) {
        if (r.bizim) return r.gecerli === false ? 'Bizim haczimiz (eski)' : 'Bizim haczimiz';
        if (r.bagli) return 'Bağlı dosyamız';
        if (r.korumali) return 'Geçerli (yakalamalı)';
        if (['icra', 'kamu_aday'].indexOf(r.sinif) >= 0) return r.gecerli ? 'Geçerli' : 'Düşmüş';
        return '';
    }
    // Borçlular sekmesi: aracın kimliği ve otopark geçmişi. Haciz durumu, sıra ve mahrumiyetler yalnız Haciz sekmesinde
    // (aracHacizAyrintisi; kullanıcı kararı 29.11.2026: iki yerde haciz görünmesi karıştırır).
    function aracKarti(a) {
        const kart = e('div', { sinif: 'i-kart', stil: 'margin-top:6px' });
        kart.appendChild(e('div', { sinif: 'ad', metin: (a.plaka || a.plaka_maskeli || 'Plaka bilinmiyor') + ' · ' + [a.marka, a.ticari_ad, a.model_yili].filter(Boolean).join(' ') }));
        kart.appendChild(e('div', { sinif: 'alt', metin: [a.cins, a.renk].filter(Boolean).join(' · ') + (a.plaka ? '' : ' · açık plaka alınamadı') }));
        if (a.egm_hata) kart.appendChild(e('div', { sinif: 'alt', metin: 'Uyarı: ' + a.egm_hata + ' — liste son kayıtlı durum olabilir.' }));
        if (a.ayrinti_hatasi) kart.appendChild(e('div', { sinif: 'alt', stil: 'color:#b84444', metin: a.ayrinti_hatasi }));
        if ((a.otopark || []).length) {
            kart.appendChild(e('details', {}, [e('summary', { metin: 'Otopark geçmişi (' + a.otopark.length + ')' })].concat(a.otopark.map(function(o) {
                return e('div', { sinif: 'alt', metin: [o.tarih, o.neden, o.otopark, [o.il, o.ilce].filter(Boolean).join('/'), o.telefon, o.teslim].filter(Boolean).join(' · ') });
            }))));
        }
        return kart;
    }
    // Haciz sekmesi: aracın haciz sırası etiketleri ve mahrumiyetleri.
    // Haciz sıraları (30.11.2026; kullanıcı: "bizden önceki sıralar görünmüyor; alacaklı, icra dairesi, tapuda borç miktarı").
    // Bütün mahrumiyet / takyidat satırları tarih sırasıyla, açık tabloda; sıra numarası yalnız sıraya giren geçerli
    // kayıtlarda (sunucu: sorgu_varlik::sira_numaralari), bizim satırımız vurgulu. Tapuda tutar ve alacaklı şerh cümlesinden;
    // araçta EGM yalnız kamu haczinde tutar gönderir, alacaklı hiç göndermez. UYAP'a istek yok.
    function hacizSiraTablosu(anahtar, serhler, tapu, ek) {
        const kap = e('div', { sinif: 'hz-siralar' });
        const tutarVar = serhler.some(function(r) { return r.tutar != null; });
        const alacakliVar = serhler.some(function(r) { return r.alacakli; });
        const bizim = serhler.filter(function(r) { return r.bizim && r.sira != null; })[0];
        const para = function(r) { return r.tutar == null ? '' : r.tutar.toLocaleString('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' ' + (r.para || 'TL'); };
        // Özet: bizden önce kaç haciz / rehin ve bilinen toplam tutar.
        if (bizim) {
            const once = serhler.filter(function(r) { return r.sira != null && r.sira < bizim.sira; });
            const tutarli = once.filter(function(r) { return r.tutar != null; });
            const toplam = tutarli.reduce(function(t, r) { return t + r.tutar; }, 0);
            kap.appendChild(e('div', { sinif: 'hz-sira-ozet' }, [e('b', { metin: once.length ? 'Bizden önce ' + once.length + ' kayıt' : 'Bizden önce kayıt yok: ilk sıradayız' }),
                once.length && tutarli.length ? e('span', { metin: ' · bilinen toplam ' + toplam.toLocaleString('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' TL'
                    + (tutarli.length < once.length ? ' (' + (once.length - tutarli.length) + ' kayıtta tutar yok)' : '') }) : null]));
        }
        const sutunlar = [
            { ad: 'Sıra', m: function(r) { return r.sira != null ? String(r.sira) : ''; }, s: function(r) { return r.sira != null ? r.sira : 9999; },
              h: function(r) { return r.sira != null ? e('b', { metin: String(r.sira) }) : e('span', { sinif: 'alt', metin: '—' }); } },
            { ad: 'Tarih', m: function(r) { return (r.tarih || r.islenme || '') + (r.fark_gun ? ' (yazı ' + r.yazi + ', ' + Math.abs(r.fark_gun) + ' gün fark)' : ''); },
              s: function(r) { return dpGunSayi(r.tarih || r.islenme); } },
            { ad: 'Tür', m: function(r) { return (SINIF_ADI[r.sinif] || r.ad || r.sablon || '') + (tapu && r.bolum ? (r.bolum === 'Zemin' ? ' · bütün parsel' : ' · pay') : ''); } },
            { ad: 'Daire / kurum', m: function(r) { return r.birim || r.kurum || r.lehtarlar || (tapu ? r.sablon : ''); },
              h: function(r) { return e('span', { title: r.cumle || r.aciklama || '', metin: r.birim || r.kurum || r.lehtarlar || (tapu ? r.sablon : '') || '—' }); } },
            { ad: 'Dosya no', m: function(r) { return r.dosya_no || (tapu ? '' : r.evrak) || ''; } }
        ];
        if (alacakliVar) sutunlar.push({ ad: 'Alacaklı', m: function(r) { return r.alacakli || ''; } });
        if (tutarVar) sutunlar.push({ ad: 'Tutar', m: para, s: function(r) { return r.tutar == null ? -1 : r.tutar; } });
        sutunlar.push({ ad: 'Durum', m: function(r) { return serhDurumu(r) || (r.sira == null ? 'Sıraya girmez' : ''); },
            h: function(r) {
                const durum = serhDurumu(r) || (r.sira == null && !r.bizim ? 'Sıraya girmez' : '');
                return e('span', {}, [durum ? e('span', { metin: durum }) : null, ek ? ek(r) : null]);
            } });
        const tablo = dpTablo(anahtar, sutunlar, serhler);
        // Satır görünümü: bizim satır vurgulu, sıraya girmeyen soluk (dpTablo satırları veriyle aynı sırada çizer; süzgeçte de doğru kalsın diye
        // her satıra veri bağlanır).
        const isaretle = function() {
            const trler = tablo.querySelectorAll('tbody tr');
            Array.prototype.forEach.call(trler, function(tr) {
                const ilk = tr.firstChild && tr.firstChild.textContent;
                tr.classList.toggle('hz-sirasiz', !ilk || ilk === '—');
            });
            const bizimNo = bizim ? String(bizim.sira) : null;
            Array.prototype.forEach.call(trler, function(tr) { tr.classList.toggle('hz-bizim', !!bizimNo && tr.firstChild && tr.firstChild.textContent === bizimNo); });
        };
        isaretle();
        new MutationObserver(isaretle).observe(tablo.querySelector('tbody'), { childList: true });
        kap.appendChild(tablo);
        if (!tapu) kap.appendChild(e('div', { sinif: 'alt', metin: 'EGM mahrumiyet kaydında alacaklı ve tutar yalnız kamu hacizlerinde gelir; icra haczinde daire ve dosya no vardır.' }));
        return kap;
    }
    function aracHacizAyrintisi(a) {
        const kart = e('div', {});
        kart.appendChild(siraEtiketleri(a, [a.tedbir ? ['Tedbir ' + a.tedbir, '#b84444', 'Tedbir satış için engel olabilir.'] : null,
            a.otopark && a.otopark.length ? ['Otopark kaydı ' + a.otopark.length, '#5a6b7a', 'Otoparka çekilme geçmişi (Borçlular sekmesinde)'] : null]));
        if (a.egm_hata) kart.appendChild(e('div', { sinif: 'alt', metin: 'Uyarı: ' + a.egm_hata + ' — liste son kayıtlı durum olabilir.' }));
        if ((a.serhler || []).length) {
            kart.appendChild(e('div', { sinif: 'hz-alt-baslik', metin: 'Haciz sıraları ve mahrumiyetler (' + a.serhler.length + ')' }));
            kart.appendChild(hacizSiraTablosu('hz-arac-' + (a.id || a.plaka), a.serhler, false));
        }
        return kart;
    }
    // Borçlular sekmesi: taşınmazın kimliği ve payları. Haciz sırası ve takyidat Haciz sekmesinde (tasinmazHacizAyrintisi).
    function tasinmazKarti(t) {
        const kart = e('div', { sinif: 'i-kart', stil: 'margin-top:6px' });
        kart.appendChild(e('div', { sinif: 'ad', metin: [t.il, t.ilce].filter(Boolean).join('/') + ' · ' + [t.mahalle, t.mevkii].filter(Boolean).join(' ') + ' · Ada ' + t.ada + ' Parsel ' + t.parsel }));
        kart.appendChild(e('div', { sinif: 'alt', metin: [t.nitelik, t.yuzolcum != null ? t.yuzolcum.toLocaleString('tr-TR') + ' m²' : '', t.tapu_mudurlugu ? t.tapu_mudurlugu + ' Tapu Md.' : '',
            t.cilt ? 'Cilt ' + t.cilt + ' Sayfa ' + t.sayfa : ''].filter(Boolean).join(' · ') }));
        if ((t.ortak_borclular || []).length) kart.appendChild(e('div', { sinif: 'alt', metin: 'Dosyanın diğer borçlusu da bu taşınmazda: ' + t.ortak_borclular.join(', ') }));
        if (t.ayrinti_hatasi) kart.appendChild(e('div', { sinif: 'alt', stil: 'color:#b84444', metin: t.ayrinti_hatasi }));
        (t.hisseler || []).forEach(function(h) {
            kart.appendChild(e('div', { stil: 'margin-top:6px' }, [e('b', { metin: 'Pay ' + h.pay + ' / ' + h.payda + ' · ' + (h.elbirligi ? 'Elbirliği (iştirak)' : (h.hisse_tip || '')) }),
                e('div', { sinif: 'alt', metin: 'Edinme: ' + [h.edinme_islem, h.edinme_sekli, h.edinme_tarihi].filter(Boolean).join(' · ') })]));
        });
        return kart;
    }
    // Haciz sekmesi: her payın haciz sırası etiketleri ve takyidatı.
    function tasinmazHacizAyrintisi(t) {
        const kart = e('div', {});
        (t.hisseler || []).forEach(function(h) {
            if ((t.hisseler || []).length > 1) kart.appendChild(e('div', { stil: 'margin-top:6px' }, [e('b', { metin: 'Pay ' + h.pay + ' / ' + h.payda + (h.elbirligi ? ' · Elbirliği (iştirak)' : '') })]));
            kart.appendChild(siraEtiketleri(h, [h.elbirligi ? ['Ortaklığın giderilmesi gerekir', '#b84444', 'Elbirliği payı doğrudan satılamaz.'] : null,
                h.kamulastirma ? ['Kamulaştırma şerhi', '#b84444', 'Satış için engel olabilir.'] : null, h.tedbir ? ['Tedbir', '#b84444', 'Satış için engel olabilir.'] : null]));
            if (h.ayrinti_hatasi) kart.appendChild(e('div', { sinif: 'alt', stil: 'color:#b84444', metin: h.ayrinti_hatasi }));
            const serhler = h.serhler || [];
            if (!serhler.length) return;
            const kararDugmesi = function(r) {
                return r.sinif === 'kamu_aday' && r.kamu_anahtar ? e('span', { stil: 'display:inline-flex;gap:4px;margin-left:4px' }, [
                    e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kamu haczi', title: (r.birim || r.lehtarlar) + ' bir kamu kurumu: bütün dosyalarda kamu haczi sayılsın',
                        onclick: function() { kamuKarar(r.kamu_anahtar, true); } }),
                    e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Değil', title: 'Kamu kurumu değil: icra haczi sayılsın', onclick: function() { kamuKarar(r.kamu_anahtar, false); } })]) : null;
            };
            kart.appendChild(e('div', { sinif: 'hz-alt-baslik', metin: 'Haciz sıraları ve takyidat (' + serhler.length + ')' }));
            kart.appendChild(hacizSiraTablosu('hz-tapu-' + t.id + '-' + h.pay + '-' + h.payda, serhler, true, kararDugmesi));
        });
        return kart;
    }
    async function kamuKarar(anahtar, kamu) {
        try { await istek('kamu_karari', { anahtar: anahtar, kamu: kamu }); bildir(kamu ? 'Kurum kamu kurumu olarak kaydedildi; sıralar yeniden hesaplandı.' : 'Kurum kamu kurumu değil olarak kaydedildi.'); seciliyiTazele(); }
        catch (x) { bildir(x.message, 'hata'); }
    }

    function tebligatlarCiz(ic, v) {
        const id = v.kunye.id;
        if (!d.tebSecim || d.tebSecim.dosya !== id) d.tebSecim = { dosya: id, liste: [] };
        const sec = d.tebSecim;
        const calisiyor = dosyaIsSuruyor(id);
        const seciliDugme = e('button', { sinif: 'i-d kucuk ana', type: 'button', disabled: calisiyor || !sec.liste.length,
            title: 'İşaretlenen tebligatların belgesi UYAP\'tan, teslim / iade durumu PTT\'den yeniden alınır (barkodu bilinen belge yeniden indirilmez). Dosyanın bütün tebligatları için: üstteki "Yalnız tebligatları al".',
            onclick: function() { dosyaGuncelle(id, { taraf: false, tebligat: true, evraklar: sec.liste.slice() }); } });
        const seciliYaz = function() { seciliDugme.textContent = 'Seçili tebligatları yeniden al (' + sec.liste.length + ')'; seciliDugme.disabled = calisiyor || !sec.liste.length; };
        seciliYaz();
        ic.appendChild(e('div', { sinif: 'i-eylem', stil: 'margin-bottom:8px' }, [seciliDugme,
            e('span', { sinif: 'alt', metin: 'Yeniden almak istediğiniz tebligatı kutusundan işaretleyin; hepsi için üstteki "Yalnız tebligatları al".' })]));
        const secimKutusu = function(no, ad) {
            const k = e('input', { type: 'checkbox', 'aria-label': 'Yeniden alınacaklara ekle: ' + ad, checked: sec.liste.indexOf(no) >= 0, stil: 'margin:2px 8px 0 0' });
            k.addEventListener('change', function() {
                const i = sec.liste.indexOf(no);
                if (k.checked && i < 0) sec.liste.push(no);
                if (!k.checked && i >= 0) sec.liste.splice(i, 1);
                seciliYaz();
            });
            return k;
        };
        // Belgelerde olup kaydedilemeyen zarflar: nedeniyle; işaretlenip yeniden sorgulanabilir.
        const alinamayan = v.alinamayan || [];
        if (alinamayan.length) {
            ic.appendChild(e('div', { sinif: 'bolum', metin: 'Belgelerde olup alınamayan zarflar (' + alinamayan.length + ')' }));
            alinamayan.forEach(function(z) {
                ic.appendChild(e('div', { sinif: 'i-kart' }, [
                    e('div', { sinif: 'b' }, [e('label', { stil: 'display:flex;align-items:flex-start;cursor:pointer' },
                        [secimKutusu(z.evrak_no, z.tur), e('div', { sinif: 'ad', metin: z.tur })]), e('span', { sinif: 'alt', metin: z.evrak_tarihi || '' })]),
                    e('div', { sinif: 'alt', metin: z.muhatap || z.aciklama }),
                    e('div', { sinif: 'uyari', metin: z.neden ? 'Alınamadı: ' + z.neden : 'Henüz alınmadı' })
                ]));
            });
            if (v.tebligatlar.length) ic.appendChild(e('div', { sinif: 'bolum', metin: 'Kayıtlı tebligatlar' }));
        }
        if (!v.tebligatlar.length) {
            if (!alinamayan.length) ic.appendChild(e('div', { sinif: 'i-bilgi', metin: 'Bu dosyada kayıtlı tebligat yok. Üstteki "Yalnız tebligatları al" ile UYAP\'tan alınır.' }));
            return;
        }
        const mazbatalar = v.mazbatalar || [];
        const fiziki = v.tebligatlar.filter(function(t) { return !t.elektronik; });
        v.tebligatlar.forEach(function(t) {
            const hareket = e('div');
            const isaret = secimKutusu(t.evrak_no, (t.tur || 'Tebligat') + ' ' + (t.evrak_tarihi || ''));
            const kart = e('div', { sinif: 'i-kart' }, [
                e('div', { sinif: 'b' }, [e('label', { stil: 'display:flex;align-items:flex-start;cursor:pointer' }, [isaret, e('div', { sinif: 'ad', metin: t.tur || 'Tebligat' })]),
                    e('span', { sinif: 'alt', metin: t.evrak_tarihi })]),
                e('div', { sinif: 'alt', metin: t.muhatap || t.aciklama }),
                e('div', { sinif: 'sat' }, [e('span', { metin: t.elektronik ? 'E-tebligat' : 'Barkod' }), e('b', { metin: t.barkod || 'henüz yok' })]),
                e('div', { sinif: 'sat' }, [e('span', { metin: 'Durum' }), e('b', { metin: (t.ptt_durumu || '—') + (t.son_islem_tarihi ? ' · ' + t.son_islem_tarihi : '') })]),
                t.teslim_sekli ? e('div', { sinif: 'sat' }, [e('span', { metin: 'Teslim / iade' }), e('b', { metin: t.teslim_sekli })]) : null,
                e('div', { sinif: 'sat' }, [e('span', { metin: 'Mazbata' }), e('b', { metin: t.mazbata_var ? (t.mazbata || 'Dosyaya döndü') : t.elektronik ? 'Gerekmez (e-tebligat)' : 'Dönmedi' })]),
                t.borclu ? e('div', { sinif: 'sat' }, [e('span', { metin: 'Borçlu' }), e('b', { metin: t.borclu })]) : null,
                t.yeniden_teblig_talebi ? e('div', { sinif: 'alt', metin: 'Yeniden tebliğ talebi gönderildi' }) : null,
                t.hareket_sayisi ? e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d kucuk', metin: 'PTT hareketleri (' + t.hareket_sayisi + ')',
                    onclick: async function() {
                        if (hareket.firstChild) { bos(hareket); return; }
                        try {
                            const h = await istek('ptt?tebligat=' + t.id);
                            h.forEach(function(x) {
                                hareket.appendChild(e('div', { sinif: 'sat' }, [e('span', { metin: (x.zaman ? gunMetni(x.zaman) + x.zaman.slice(10) : '') }),
                                    e('b', { metin: x.aciklama + (x.yer ? ' · ' + x.yer : '') + (x.detay ? ' · ' + x.detay : '') })]));
                            });
                        } catch (x) { bildir(x.message, 'hata'); }
                    } })]) : null,
                hareket
            ]);
            if (!t.elektronik) {
                kart.title = 'Sağ tık: mazbatayı bu tebligata bağla';
                kart.addEventListener('contextmenu', function(ev) { tebligatMazbataMenusu(ev, id, t, mazbatalar); });
            }
            ic.appendChild(kart);
        });
        // Fiziki mazbatalar çoğu zaman fotoğraf olarak taranır (barkodsuz): hangi tebligatın olduğu sağ tıkla elle bağlanır.
        if (mazbatalar.length) {
            ic.appendChild(e('div', { sinif: 'bolum', metin: 'Mazbata evrakları (' + mazbatalar.length + ')' }));
            ic.appendChild(e('div', { sinif: 'alt', stil: 'margin:-2px 0 8px', metin: 'Sağ tıkla (dokunmatikte uzun basarak) mazbatayı bir tebligata bağlayabilirsiniz.' }));
            mazbatalar.forEach(function(m) {
                const bagli = m.elle_tebligat ? v.tebligatlar.find(function(t) { return t.evrak_no === m.elle_tebligat; }) : null;
                const kart = e('div', { sinif: 'i-kart i-mazbata', title: 'Sağ tık: tebligata bağla' }, [
                    e('div', { sinif: 'b' }, [e('div', { sinif: 'ad', metin: m.tur }), e('span', { sinif: 'alt', metin: m.evrak_tarihi || '' })]),
                    m.aciklama ? e('div', { sinif: 'alt', metin: m.aciklama }) : null,
                    e('div', { sinif: 'alt', stil: 'margin-top:4px' }, m.elle_tebligat
                        ? ['Elle bağlı: ', e('b', { metin: bagli ? tebligatEtiketi(bagli) : 'evrak ' + m.elle_tebligat }),
                           m.iade ? ' · iade döndü (tebliğ edilemedi)' + (m.teblig_tarihi ? ' ' + m.teblig_tarihi : '')
                               : (m.teblig_tarihi ? ' · mazbatadaki tebliğ tarihi ' + m.teblig_tarihi : '')]
                        : ['Elle bağ yok'])
                ]);
                kart.addEventListener('contextmenu', function(ev) { mazbataTebligatMenusu(ev, id, m, fiziki); });
                ic.appendChild(kart);
            });
        }
    }
    // ── Mazbata ↔ tebligat elle bağı: ortak yardımcılar (UYAP dosya penceresindeki menü, uyap_proxy.rs, aynı kuralı uygular) ──
    function mazbataHucresi(t) {
        if (t.mazbata_var) return e('span', { sinif: 'mz', title: t.mazbata || 'Mazbata dosyaya döndü', metin: 'Döndü' });
        if (t.elektronik) return e('span', { sinif: 'silik', title: 'E-tebligatta fiziki mazbata dönmez; tebliğ UETS kaydından sayılır.', metin: 'Gerekmez (e-tebligat)' });
        return e('span', { sinif: 'silik', metin: 'Dönmedi' });
    }
    // "26/04/2024", "26.04.2024 10:12", "2024-04-26" → karşılaştırılabilir yyyymmdd sayısı; tarih yoksa 0.
    function gunSayisi(s) {
        let m = /^(\d{2})[\/.](\d{2})[\/.](\d{4})/.exec(String(s || '').trim());
        if (m) return +(m[3] + m[2] + m[1]);
        m = /^(\d{4})-(\d{2})-(\d{2})/.exec(String(s || '').trim());
        return m ? +(m[1] + m[2] + m[3]) : 0;
    }
    function isoGun(s) { const n = gunSayisi(s); return n ? String(n).replace(/^(\d{4})(\d{2})(\d{2})$/, '$1-$2-$3') : ''; }
    function teslimEdildi(t) { return String(t.ptt_durumu || '').toLocaleLowerCase('tr-TR').indexOf('teslim edildi') >= 0; }
    // PTT'de tebliğ günü var mı (eski barkodlar PTT'nin sisteminden silinir: "KAYIT YOK").
    function tebligGunuVar(t) { return teslimEdildi(t) && !!gunSayisi(t.son_islem_tarihi); }
    function tebligatEtiketi(t) {
        const ptt = !t.ptt_durumu ? 'PTT sorgulanmadı'
            : (teslimEdildi(t) ? 'Teslim edildi' : t.ptt_durumu) + (t.son_islem_tarihi ? ' ' + String(t.son_islem_tarihi).slice(0, 10) : '');
        return [String(t.evrak_tarihi || '').slice(0, 10), t.tur || 'Tebligat', t.muhatap, t.barkod || 'barkodsuz', ptt,
                t.mazbata_var ? 'mazbata döndü' : 'mazbata dönmedi'].filter(Boolean).join(' · ');
    }
    // Mazbatanın bağlanabileceği PTT tebligatları. Mazbata kendi tebligatından önce dönemez: evrak günü mazbatadan sonra
    // olan elenir. Önerilen: teslim edilmiş, mazbatası dönmemiş (ya da zaten bu mazbataya bağlı), teslim günü mazbatadan
    // sonra olmayan; birden çoksa teslim günü mazbataya en yakın olan. Yoksa mazbatası dönmemiş en yeni tebligat.
    // (2023/22468: 29.04.2024 mazbatası Kasım 2023 tebligatına bağlanmıştı; asıl sahibi 26.04.2024'te teslim edilendi.)
    function mazbataAdaylari(m, fiziki) {
        const mg = gunSayisi(m.evrak_tarihi);
        const uygun = fiziki.filter(function(t) { const tg = gunSayisi(t.evrak_tarihi); return !mg || !tg || tg <= mg; });
        const serbest = function(t) { return !t.mazbata_var || t.evrak_no === m.elle_tebligat; };
        const puan = function(t) {
            const sg = gunSayisi(t.son_islem_tarihi);
            if (teslimEdildi(t) && serbest(t) && sg && (!mg || sg <= mg)) return 3e8 + sg;
            if (serbest(t)) return 1e8 + gunSayisi(t.evrak_tarihi);
            return gunSayisi(t.evrak_tarihi);
        };
        const liste = uygun.slice().sort(function(a, b) { return puan(b) - puan(a); });
        return { liste: liste, onerilen: liste.length && puan(liste[0]) >= 1e8 ? liste[0] : null, elenen: fiziki.length - uygun.length };
    }
    // Tebliğ günü PTT'de olmayan tebligata bağlarken mazbatanın sonucu sorulur: tebliğ edildiyse mazbatadaki tebliğ tarihi
    // (boş bırakılabilir); iade döndüyse tarih istenmez (26.11.2026, kullanıcı bulgusu: iade dönen tebligatın tebliğ tarihi
    // olmaz). tamam(gun, iade). İade işaretli bağda tebligat İade sayılır, kesinleşme başlamaz (icra_durum.rs).
    function tebligTarihiSor(t, m, tamam) {
        if (tebligGunuVar(t)) { tamam(null, false); return; }
        const ortu = e('div', { sinif: 'i-ortu', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Mazbatanın sonucu' });
        const kapat = function() { ortu.remove(); };
        ortu.addEventListener('mousedown', function(ev) { if (ev.target === ortu) kapat(); });
        const bugun = new Date();
        const ust = isoGun(m && m.evrak_tarihi) || [bugun.getFullYear(), String(bugun.getMonth() + 1).padStart(2, '0'), String(bugun.getDate()).padStart(2, '0')].join('-');
        const tarih = e('input', { type: 'date', 'aria-label': 'Mazbatadaki tebliğ tarihi', min: isoGun(t.evrak_tarihi) || null, max: ust,
                                   value: (m && !m.iade && isoGun(m.teblig_tarihi)) || null });
        const bagla = function(deger, iade) { kapat(); tamam(deger, !!iade); };
        ortu.appendChild(e('div', { sinif: 'i-pencere', stil: 'width:min(500px,calc(100vw - 24px))' }, [
            e('div', { stil: 'font-weight:700;font-size:15px', metin: 'Mazbatanın sonucu' }),
            e('div', { sinif: 'alt', stil: 'margin:6px 0 8px', metin: 'Bu tebligatın tebliğ günü PTT\'de yok (eski barkodlar PTT\'nin sisteminden silinir).' }),
            e('div', { stil: 'font-weight:600', metin: tebligatEtiketi(t) }),
            e('div', { stil: 'font-weight:700;margin-top:14px', metin: 'Tebliğ edildi' }),
            e('div', { sinif: 'alt', metin: 'Mazbatada yazan tebliğ tarihini girerseniz kesinleşme bu günden hesaplanır.' }),
            e('label', { stil: 'display:flex;align-items:center;gap:8px;margin:8px 0' }, ['Tebliğ tarihi', tarih]),
            e('div', { stil: 'display:flex;gap:8px;justify-content:flex-end;flex-wrap:wrap' }, [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Tarihsiz bağla', title: 'Bağ kurulur; kesinleşme için tebliğ günü yine bilinmez', onclick: function() { bagla(null, false); } }),
                e('button', { sinif: 'i-d ana', type: 'button', metin: 'Tebliğ edildi olarak bağla', onclick: function() {
                    if (!tarih.value) { bildir('Tebliğ tarihini girin ya da "Tarihsiz bağla"yı seçin.'); return; }
                    bagla(tarih.value, false);
                } })]),
            e('div', { stil: 'font-weight:700;margin-top:14px', metin: 'İade döndü' }),
            e('div', { sinif: 'alt', metin: 'Tebliğ tarihi gerekmez. Tebligat İade sayılır; kesinleşme başlamaz, "ödeme emri iade dönen" işlemlerinde görünür.' }),
            e('div', { stil: 'display:flex;gap:8px;justify-content:space-between;flex-wrap:wrap;margin-top:8px' }, [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: kapat }),
                e('button', { sinif: 'i-d tehlike', type: 'button', metin: 'İade döndü (tebliğ edilemedi)', onclick: function() { bagla(null, true); } })])
        ]));
        kok.appendChild(ortu);
        tarih.focus();
    }
    async function mazbataBagla(dosya, tebligat, mazbata, tebligTarihi, iade) {
        try {
            await istek('mazbata_bagla', { dosya: dosya, tebligat: tebligat, mazbata: mazbata, teblig_tarihi: tebligTarihi || null, iade: !!iade });
            bildir(!mazbata ? 'Bağ kaldırıldı; mazbatanın hangi tebligata ait olduğunu yeniden program belirler.'
                : iade ? 'Mazbata bağlandı: iade (tebliğ edilemedi); tebliğ durumu yeniden hesaplandı.'
                : 'Mazbata tebligata bağlandı; tebliğ ve kesinleşme yeniden hesaplandı.');
            seciliyiTazele();
        } catch (x) { bildir(x.message, 'hata'); }
    }
    function tarihleBagla(dosya, t, m) {
        tebligTarihiSor(t, m, function(gun, iade) { mazbataBagla(dosya, t.evrak_no, m.evrak_no, gun, iade); });
    }
    function bagSonucuMetni(m) {
        return m.iade ? 'Mazbata sonucunu değiştir (iade döndü' + (m.teblig_tarihi ? ' ' + m.teblig_tarihi : '') + ')'
            : m.teblig_tarihi ? 'Tebliğ tarihini değiştir (' + m.teblig_tarihi + ')' : 'Mazbatanın sonucunu / tebliğ tarihini gir';
    }
    function sagMenu(ev, gruplar) {
        if (!window.__uyapSagMenuAc) return;
        ev.preventDefault();
        ev.stopPropagation();
        window.__uyapSagMenuAc(ev.clientX, ev.clientY, gruplar);
    }
    function tebligatMazbataMenusu(ev, dosya, t, mazbatalar) {
        // Mazbata tebligatından önce dönemez: evrak günü tebligattan önce olan mazbata listelenmez.
        const tg = gunSayisi(t.evrak_tarihi);
        const uygun = mazbatalar.filter(function(m) { const mg = gunSayisi(m.evrak_tarihi); return m.elle_tebligat !== t.evrak_no && (!tg || !mg || mg >= tg); });
        const secenek = uygun.map(function(m) {
            return [m.tur + (m.evrak_tarihi ? ' · ' + m.evrak_tarihi : '') + (m.elle_tebligat ? ' (başka tebligattan alınır)' : ''),
                    function() { tarihleBagla(dosya, t, m); }];
        });
        const gruplar = [[['Mazbata bağla · ' + tebligatEtiketi(t), null]].concat(secenek.length ? secenek
            : [[mazbatalar.length ? 'Bu tebligattan sonra dönmüş, bağlanabilecek mazbata yok' : 'Dosyada bağlanabilecek mazbata evrakı yok', null]])];
        if (t.mazbata_elle) {
            const bagli = mazbatalar.find(function(m) { return m.elle_tebligat === t.evrak_no; });
            const g = [['Elle bağı kaldır', function() { mazbataBagla(dosya, t.evrak_no, null); }]];
            if (bagli && !tebligGunuVar(t)) g.unshift([bagSonucuMetni(bagli), function() { tarihleBagla(dosya, t, bagli); }]);
            gruplar.push(g);
        }
        sagMenu(ev, gruplar);
    }
    function mazbataTebligatMenusu(ev, dosya, m, fiziki) {
        const a = mazbataAdaylari(m, fiziki);
        const secenek = a.liste.filter(function(t) { return t.evrak_no !== m.elle_tebligat; }).map(function(t) {
            return [(t === a.onerilen ? '★ Önerilen: ' : '') + tebligatEtiketi(t), function() { tarihleBagla(dosya, t, m); }];
        });
        const gruplar = [[['Tebligata bağla · ' + m.tur + (m.evrak_tarihi ? ' ' + m.evrak_tarihi : ''), null]].concat(secenek.length ? secenek
            : [[a.elenen ? 'Bu mazbatadan önce giden başka PTT tebligatı yok' : 'Dosyada PTT ile giden başka tebligat yok', null]])];
        if (m.elle_tebligat) {
            const bagli = fiziki.find(function(t) { return t.evrak_no === m.elle_tebligat; });
            const g = [['Elle bağı kaldır', function() { mazbataBagla(dosya, m.elle_tebligat, null); }]];
            if (bagli && !tebligGunuVar(bagli)) g.unshift([bagSonucuMetni(m), function() { tarihleBagla(dosya, bagli, m); }]);
            gruplar.push(g);
        }
        sagMenu(ev, gruplar);
    }

    // Belgeler (24.11.2026): bu dosyaya bağlı büro belgeleri (Armonia Yazı, belge_veri.rs). Liste kişinin
    // görebildikleri (oluşturan + bağlı işlerin kişileri + yöneticiler).
    function belgelerCiz(ic, v) {
        const k = v.kunye;
        const editor = !!window.__cuYaziBelgeAc;
        const ust = e('div', { sinif: 'i-eylem', stil: 'display:flex;gap:6px;flex-wrap:wrap;margin-bottom:8px' }, [
            e('button', { sinif: 'i-d kucuk ana', metin: '+ Yeni belge yaz', disabled: !editor, title: 'Armonia Yazı bu dosyaya bağlı açılır; Kaydet büro veritabanına yazar',
                onclick: function() { window.__cuYaziYeni({ buroDosyaId: k.id, birimAdi: k.birim, dosyaNo: k.dosya_no }); } })
        ]);
        const liste = e('div', {}, [e('div', { sinif: 'i-bilgi', metin: 'Yükleniyor…' })]);
        ic.appendChild(ust);
        ic.appendChild(liste);
        ic.appendChild(e('div', { sinif: 'alt', stil: 'margin-top:8px', metin: 'UYAP\'a göndermek için belgeyi UYAP dosya kartından açın ("UYAP\'ta aç" → "Editörde yaz" ya da belge çubuğunda "Yazı\'da aç").' }));
        istek('is/belge_liste?dosya=' + encodeURIComponent(k.id)).then(function(s) {
            bos(liste);
            if (!s.length) { liste.appendChild(e('div', { sinif: 'i-bilgi', metin: 'Bu dosyada büroya kaydedilmiş (görebildiğiniz) belge yok.' })); return; }
            s.forEach(function(b) {
                const bilgi = ['sürüm ' + b.son_surum, b.guncelleme, b.olusturan, b.imzali ? 'e-imzalı' : '', b.is_sayisi ? b.is_sayisi + ' işte' : '',
                               b.gonderim ? 'UYAP\'a gönderildi ' + b.gonderim.zaman + ' (' + b.gonderim.tur_adi + ')' : ''].filter(Boolean).join(' · ');
                liste.appendChild(e('div', { sinif: 'i-olay' }, [
                    e('div', { stil: 'display:flex;justify-content:space-between;gap:8px;align-items:center' }, [
                        e('div', { stil: 'min-width:0' }, [e('div', { stil: 'font-weight:600', metin: b.ad }), e('div', { sinif: 'alt', metin: bilgi })]),
                        e('span', { stil: 'display:flex;gap:4px;flex:none' }, [
                            e('button', { sinif: 'i-d kucuk', metin: 'Aç', disabled: !editor, title: 'Armonia Yazı\'da aç', onclick: function() { window.__cuYaziBelgeAc(b.id); } }),
                            e('button', { sinif: 'i-d kucuk tehlike', metin: 'Sil', title: 'Bütün sürümleriyle kalıcı olarak sil (geri alınamaz)', onclick: async function(ev) {
                                const dg = ev.currentTarget;
                                if (!dg.dataset.onay) { dg.dataset.onay = '1'; dg.textContent = 'Emin misiniz?'; setTimeout(function() { delete dg.dataset.onay; dg.textContent = 'Sil'; }, 4000); return; }
                                dg.disabled = true;
                                try { await istek('is/belge_sil', { id: b.id }); aktifCiz(); }
                                catch (x) { dg.disabled = false; bildir(x.message, 'hata'); }
                            } })
                        ])
                    ])
                ]));
            });
        }).catch(function(x) { bos(liste); liste.appendChild(e('div', { sinif: 'i-bilgi', metin: 'Belgeler alınamadı: ' + x.message })); });
    }

    // Dosya kartı → Haciz: dosyanın haciz adımları, en yenisi üstte. Her adım bir kart: tür ve konu, durum, talep / karar,
    // işlem, sonuç, beklenen süre; altında evraklar ve muhatap başına tebligat ile cevap. Yalnız veritabanından.
    // Dosya kartı → Haciz: önce araç ve taşınmaz kartları (son sorgunun ayrıntısı, haczimizin durumu ve geçmişi: eski
    // haciz o varlığın geçmişinde "Yenilendi" yazar), sonra bunlara bağlanmayan haciz adımları (banka, maaş …).
    // ── Ne yapılacak → Maaş haczi (30.11.2026): güncel işverene maaş haczi talebi (maas_haczi_gonder.rs). Önce plan kutusu:
    // masraf (e-barobirlik kart), istek sayısı, e-imza; işveren dosyada aracı kurum değilse ekleme AYRICA işaretlenir
    // (kullanıcı: "sorgusuz sualsiz taraf ekleme olmasın"). Adres sırası: e-tebligat → MERSİS (tüzel) / MERNİS (gerçek kişi).
    function maasPlaniAc(x) {
        const dp = d.dp;
        if (!dp) return;
        dp.maasPlan = { bag: x.bag, anahtar: x.anahtar, taraf_ekle: false };
        dp.sekme = 'yapilacak'; dp.kaydir = 0;
        aktifCiz();
        setTimeout(function() { const el = document.querySelector('#cu-dp [data-bolum="maas"]'); if (el) el.scrollIntoView({ block: 'start' }); }, 0);
    }
    function dpMaasKarti(sayfa, s) {
        const dp = d.dp, k = s.veri.kunye;
        const l = maasIsverenleri(s.maas).filter(function(x) { return x.guncel || x.durum === 'yeniden'; });
        if (!l.length) return;
        const calisiyor = dosyaIsSuruyor(k.id);
        const kart = e('section', { sinif: 'i-kart dp-kart', 'data-bolum': 'maas' }, [e('h3', { metin: 'Maaş haczi' })]);
        l.forEach(function(x) {
            const dm = maasDurumu(x);
            const satir = e('div', { sinif: 'dp-maas-satir', 'data-isveren': x.anahtar }, [
                e('div', { sinif: 'dp-maas-isv' }, [e('b', { metin: x.unvan }), dpHap(dm[0], dm[1]), e('span', { sinif: 'dp-not', stil: 'margin:0', metin: x.borclu + (x.kamu ? ' · kamu' : ' · 4/A özel') + (x.donem ? ' · son prim dönemi ' + x.donem : '') })]),
                e('div', { sinif: 'dp-not', stil: 'margin-top:2px', metin: maasDurumMetni(x) })]);
            const plan = dp.maasPlan && dp.maasPlan.bag === x.bag && dp.maasPlan.anahtar === x.anahtar ? dp.maasPlan : null;
            if (!plan) {
                if (maasGonderilebilir(x)) satir.appendChild(e('div', { sinif: 'i-eylem', stil: 'margin-top:4px' }, [
                    e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Maaş haczi gönder…', 'data-maas-gonder': x.anahtar, disabled: calisiyor,
                        title: calisiyor ? 'Bu dosyada süren bir işlem var' : 'Önce plan kutusu açılır; onaylamadan UYAP\'a istek gitmez', onclick: function() { maasPlaniAc(x); } })]));
            } else {
                if (!x.kimlik) plan.taraf_ekle = false;
                const ekleKutusu = !x.kimlik ? null : e('input', { type: 'checkbox', id: 'dp-maas-ekle', checked: plan.taraf_ekle,
                    onchange: function(ev) { plan.taraf_ekle = ev.target.checked; aktifCiz(); } });
                const istek = 6 + (plan.taraf_ekle ? 4 : 0);
                satir.appendChild(e('div', { sinif: 'sg-kutu dp-maas-plan', role: 'group', 'aria-label': 'Maaş haczi gönderim planı' }, [
                    e('div', { stil: 'font-weight:600', metin: 'Maaş haczi talebi: UYAP\'a ' + (plan.taraf_ekle ? 'en çok ' : '') + istek + ' istek + e-imza (girişteki PIN kullanılır, yeniden sorulmaz)' }),
                    e('ul', { sinif: 'dp-maas-adim' }, [
                        e('li', { metin: 'Dosyayı bulma 1 · borçlu listesi 1 · haciz talep türleri 1 · dosyadaki aracı kişi / kurumlar 1 · talep evrakı 1 · gönderim 1' }),
                        e('li', { metin: 'Masraf: UYAP\'ın bildirdiği talep masrafı (bugün 440 TL) e-barobirlik kartla ödenir.' }),
                        e('li', { metin: 'Maaş veren kurum: dosyada aracı kişi / kurum olarak kayıtlıysa o kullanılır (yeniden eklenmez).' }),
                        x.durum === 'belirsiz' ? e('li', { metin: 'Dikkat: dosyada işvereni bilinmeyen bir maaş haczi adımı var; aynı işverene gitmiş olabilir.' }) : null,
                        x.durum === 'yeniden' ? e('li', { metin: 'Borçlu işe yeniden başlamış; önceki talep ' + (x.son_talep || '') + '.' }) : null]),
                    ekleKutusu ? e('label', { sinif: 'dp-nf-sec', for: 'dp-maas-ekle', stil: 'margin-top:4px' }, [ekleKutusu,
                        e('span', { metin: 'İşveren dosyada aracı kişi / kurum değilse ekle (+4 istek; adres: e-tebligat, yoksa ' + (x.kimlik === 'tckn' ? 'MERNİS' : 'MERSİS') + ')' })]) : null,
                    !x.kimlik ? e('div', { sinif: 'dp-maas-eklenemez', role: 'note', stil: 'margin-top:8px;padding:9px 12px;border-radius:9px;background:var(--cu-d-uyari-zemin,#fdf3d7);color:var(--cu-d-uyari-yazi,#735507);font-size:13px;line-height:1.45' }, [
                        e('b', { metin: 'Bu işvereni program dosyaya ekleyemez: ' }),
                        e('span', { metin: 'SGK kaydında vergi numarası da T.C. kimlik numarası da yok (yanlış kurum eklenmesin diye). İşveren dosyada aracı kişi / kurum olarak zaten kayıtlıysa talep gönderilir; değilse önce UYAP\'ta "Taraf Ekle" ile ekleyin, sonra buradan gönderin.' })]) : null,
                    e('details', { sinif: 'hz-talep' }, [e('summary', { metin: 'Talep metni' }), e('div', { sinif: 'hz-talep-metni', metin: x.talep_metni })]),
                    e('div', { sinif: 'i-eylem', stil: 'margin-top:6px' }, [
                        e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Gönder (440 TL)', disabled: calisiyor, 'data-maas-onay': x.anahtar,
                            onclick: async function() {
                                const g = { taraf: false, tebligat: false, maas_haczi: { bag: x.bag, isveren: x.anahtar, taraf_ekle: !!plan.taraf_ekle } };
                                dp.maasPlan = null;
                                await dosyaGuncelle(k.id, g);
                                aktifCiz();
                            } }),
                        e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { dp.maasPlan = null; aktifCiz(); } })])]));
            }
            kart.appendChild(satir);
        });
        kart.appendChild(e('div', { sinif: 'dp-not', metin: 'İlerleme yukarıdaki "Dosyanın işleri" kutusunda. Güncel işveren: çıkışı olmayan ve son prim dönemi son dört ayda olan. Sonuç Ne oldu → Haciz bölümündeki işveren kartında ve evrak listesi alınınca haciz adımlarında görünür.' }));
        sayfa.appendChild(kart);
    }
    // ── Maaş haczi (30.11.2026; kullanıcı: "SGK 4/a işveren bilgileri var bak orayı inceler misin"). Sunucu: maas_haczi.rs.
    // Borçlunun SGK işverenleri (bütün dosyaların sorgularından), bu dosyada o işverene maaş haczi gitmiş mi (talep metni ya da
    // tebligat muhatabı), UYAP'ın talep cümlesi. Güncel işveren: çıkışı yok ve son prim dönemi son dört ayda. UYAP'a istek yok.
    function maasIsverenleri(maas) {
        const l = [];
        ((maas && maas.borclular) || []).forEach(function(b) { (b.isverenler || []).forEach(function(x) { l.push(Object.assign({ bag: b.bag, borclu: b.ad }, x)); }); });
        return l;
    }
    const MAAS_DURUM = { gonderildi: ['Maaş haczi gitti', 'iyi'], gonderilmedi: ['Bu işverene maaş haczi gitmemiş', 'uyari'], belirsiz: ['Belirsiz', 'notr'],
        yeniden: ['İşe yeniden başlamış: yeni müzekkere gerekebilir', 'uyari'] };
    // Durum etiketi: talep var ama müzekkere (tebligat / KEP) henüz yoksa "talep edildi"; müzekkere çıktıysa "gitti" (kullanıcı 30.11.2026).
    function maasDurumu(x) {
        const d = MAAS_DURUM[x.durum] || [x.durum, 'notr'];
        if (x.durum !== 'gonderildi') return d;
        const t = x.tebligat;
        // Fiziki tebligat: aşaması (oluşturuldu → postaya verildi → tebliğ / iade).
        if (t && t.asama) {
            const a = { olusturuldu: ['Tebligat oluşturuldu', 'bilgi'], postada: ['Postaya verildi', 'bilgi'], edildi: ['Maaş haczi tebliğ edildi', 'iyi'],
                iade: ['Tebligat iade döndü', 'kritik'], e_tebligat: ['Maaş haczi gitti (e-tebligat)', 'iyi'] }[t.asama];
            if (a) return a;
        }
        const gitti = !!(x.zincir && (t || x.zincir.tebligat_sayi > 0 || (x.kamu && x.zincir.kep)));
        return [gitti ? 'Maaş haczi gitti' : 'Maaş haczi talep edildi', 'iyi'];
    }
    // Maaş haczi gönderilebilir mi (gönderilmemiş ya da işe yeniden başlamış; belirsizde uyarıyla).
    function maasGonderilebilir(x) { return x.guncel && (x.durum === 'gonderilmedi' || x.durum === 'yeniden' || x.durum === 'belirsiz'); }
    const TEB_SONUC = { edildi: 'tebliğ edildi', iade: 'iade döndü', '': 'sonuç bekleniyor', bekliyor: 'sonuç bekleniyor' };
    function maasDurumMetni(x) {
        const z = x.zincir, t = x.tebligat;
        const p = x.program;
        const pm = p ? (p.sonuc === 'gonderildi' ? ' · programdan gönderildi ' + p.gun : ' · son deneme ' + p.gun + ': ' + ({ red: 'UYAP reddetti', engel: 'gönderilmedi', belirsiz: 'ulaştı mı bilinmiyor' }[p.sonuc] || p.sonuc) + (p.mesaj ? ' (' + p.mesaj + ')' : '')) : '';
        if (x.durum === 'yeniden') return 'Bu işverene daha önce maaş haczi gitmiş (son talep ' + (x.son_talep || '?') + ') ama borçlu ' + (x.giris || '') + ' günü işe yeniden başlamış.' + pm;
        if (p && !z) return (p.sonuc === 'gonderildi' ? 'Programdan gönderildi ' + p.gun + '; evrak listesi alınınca haciz adımlarına düşer.' : 'Bu dosyada bu işverene maaş haczi talebi yok.') + (p.sonuc === 'gonderildi' ? '' : pm);
        if (x.durum === 'belirsiz') return 'Dosyada maaş haczi adımı var ama hangi işverene olduğu belge okunmadığı için bilinmiyor ("Haciz durumunu UYAP\'tan al" belgeyi okur).';
        if (!z) return (x.guncel ? 'Bu dosyada bu işverene maaş haczi talebi yok.' : 'Eski işveren: bu dosyada bu işverene maaş haczi yok.') + pm;
        return ['Talep ' + (z.talep || 'tarihi bilinmiyor') + (z.karar ? ' → ' + z.karar : '') + pm,
            x.kamu && z.kep ? 'yazı KEP ile gitti' : t ? maasTebligatMetni(t) : 'tebligat kaydı yok'].join(' · ');
    }
    // Tebligat satırı. Fiziki tebligatta üç aşama sırayla: oluşturuldu → postaya verildi → tebliğ durumu (kullanıcı 30.11.2026).
    function maasTebligatMetni(t) {
        const cevap = t.cevapli ? ' · cevap geldi' : '';
        if (!t.asama) return 'tebligat ' + (t.gun || '') + ' ' + (TEB_SONUC[t.sonuc] || t.sonuc) + (t.sonuc_gunu ? ' ' + t.sonuc_gunu : '') + cevap;
        if (t.e_tebligat) return 'e-tebligat ' + (t.gun || '') + ' · ' + (t.asama === 'e_tebligat' ? 'sonuç bekleniyor' : TEB_SONUC[t.sonuc] || t.sonuc) + (t.sonuc_gunu ? ' ' + t.sonuc_gunu : '') + cevap;
        const sonuc = t.asama === 'edildi' || t.asama === 'iade';
        const posta = t.asama === 'postada' || sonuc;
        return ['tebligat oluşturuldu ' + (t.gun || ''),
            posta ? 'postaya verildi' + (t.ptt && !sonuc ? ' (PTT: ' + t.ptt + (t.ptt_gunu ? ' ' + t.ptt_gunu : '') + ')' : '') : 'henüz postaya verilmedi',
            sonuc ? (TEB_SONUC[t.sonuc] || t.sonuc) + (t.sonuc_gunu ? ' ' + t.sonuc_gunu : '') : posta ? 'tebliğ bekleniyor' : ''].filter(Boolean).join(' · ') + cevap;
    }
    function metniKopyala(m) {
        const yedek = function() { const t = e('textarea', { stil: 'position:fixed;left:-9999px' }); t.value = m; document.body.appendChild(t); t.select(); try { document.execCommand('copy'); } catch (x) {} t.remove(); };
        if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(m).then(function() { bildir('Talep metni kopyalandı.', 'tamam'); }, function() { yedek(); bildir('Talep metni kopyalandı.', 'tamam'); });
        else { yedek(); bildir('Talep metni kopyalandı.', 'tamam'); }
    }
    function maasKartlari(ic, maas, dpIcinde) {
        const l = maasIsverenleri(maas);
        const cokBorclu = ((maas && maas.borclular) || []).filter(function(b) { return (b.isverenler || []).length; }).length > 1;
        ic.appendChild(e('div', { sinif: 'hz-bolum', metin: 'Maaş haczi: işverenler (' + l.length + ')' }));
        l.forEach(function(x) {
            const dm = maasDurumu(x);
            const ton = x.guncel ? dm[1] : 'notr';
            const kart = e('div', { sinif: 'i-kart hz-kart hz-maas', 'data-durum': x.durum, stil: 'box-shadow:inset 3px 0 0 var(--cu-d-' + ton + ')' });
            kart.appendChild(e('div', { sinif: 'hz-kart-bas' }, [e('b', { metin: (cokBorclu ? x.borclu + ' · ' : '') + x.unvan }),
                dpHap(x.durum === 'gonderildi' && x.zincir && x.zincir.talep && !(x.tebligat && x.tebligat.asama) ? dm[0] + ' (' + x.zincir.talep + ')' : dm[0], ton),
                x.guncel ? null : dpHap('Eski işveren', 'notr')]));
            kart.appendChild(e('div', { sinif: 'alt', metin: [x.kamu ? 'Kamu (4/C)' : '4/A özel işveren', x.vergi ? 'VKN ' + x.vergi : '', x.sicil ? 'Sicil ' + x.sicil : '',
                x.giris ? 'işe giriş ' + x.giris : '', x.donem ? 'son prim dönemi ' + x.donem : '', x.cikis ? 'çıkış ' + x.cikis : '', x.gorev].filter(Boolean).join(' · ') }));
            if (x.adres || x.il) kart.appendChild(e('div', { metin: 'Adres: ' + (x.adres || [x.ilce, x.il].filter(Boolean).join(' / ')) }));
            if (x.araci === 'Alt İşveren' && x.asil_unvan) kart.appendChild(e('div', { sinif: 'alt', metin: 'Alt işveren; asıl işveren ' + x.asil_unvan + (x.asil_adres ? ' (' + x.asil_adres + ')' : '') }));
            if (x.kamu) kart.appendChild(e('div', { sinif: 'alt', metin: 'Kamu işveren: haciz yazısı KEP ile gider, tebligat beklenmez.' }));
            kart.appendChild(e('div', { sinif: 'hz-maas-durum', metin: maasDurumMetni(x) }));
            const metin = e('div', { sinif: 'hz-talep-metni', metin: x.talep_metni });
            const dugmeler = [e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Talep metnini kopyala', title: 'UYAP\'ın maaş haczi talep cümlesi, bu işverenin bilgileriyle',
                onclick: function() { metniKopyala(x.talep_metni); } })];
            if (dpIcinde && d.dp && !d.dp.pdf) {
                if (maasGonderilebilir(x)) dugmeler.push(e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Maaş haczi gönder…', 'data-haciz-gonder': 'maas',
                    title: 'Ne yapılacak sekmesindeki plan kutusunu açar (masraf, istek sayısı, onay)', onclick: function() { maasPlaniAc(x); } }));
                const z = x.zincir || {};
                const adim = dpHacizAdimlari('maas', { gonderildi: x.durum === 'gonderildi', z: { durum_kod: z.durum_kod, tebligat_sayi: z.tebligat_sayi, asama: x.tebligat && x.tebligat.asama } }, x.kamu)[0];
                if (adim && x.durum !== 'belirsiz' && dpSablon(adim.anahtar)) dugmeler.push(e('button', { sinif: 'i-d kucuk', type: 'button', 'data-adim': adim.anahtar,
                    metin: 'İş ata: ' + dpSablon(adim.anahtar).baslik, onclick: function() {
                        dpIsAta({ anahtar: adim.anahtar, konu: 'haciz:maas:' + x.anahtar, taraf_id: x.bag, taraf_adi: x.borclu, ek: x.unvan, aciklama: x.talep_metni });
                    } }));
            }
            kart.appendChild(e('details', { sinif: 'hz-talep' }, [e('summary', { metin: 'Talep metni' }), metin]));
            kart.appendChild(e('div', { sinif: 'i-eylem', stil: 'flex-wrap:wrap;margin-top:6px' }, dugmeler));
            ic.appendChild(kart);
        });
        if (maas && maas.isvereni_bilinmeyen_adim) ic.appendChild(e('div', { sinif: 'alt', metin: maas.isvereni_bilinmeyen_adim + ' maaş haczi adımının işvereni bilinmiyor (talep belgesi okunmadı).' }));
    }
    function hacizAdimlariCiz(ic, h, maas, dpIcinde) {
        const adimlar = (h && h.zincirler) || [];
        const varliklar = (h && h.varliklar) || [];
        if (maasIsverenleri(maas).length) maasKartlari(ic, maas, !!dpIcinde);
        if (!adimlar.length && !varliklar.length) { if (!maasIsverenleri(maas).length) ic.appendChild(e('div', { sinif: 'i-bilgi', metin: 'Bu dosyada kayıtlı haciz adımı yok.' })); return; }
        ic.appendChild(e('div', { sinif: 'alt', stil: 'margin-bottom:8px',
            metin: (varliklar.length ? 'Araç ve taşınmaz: son borçlu sorgusu ve haciz adımları birlikte. ' : '') + 'Haciz adımları evrak listesi, tebligat kayıtları ve okunan belgelerden.'
                + (h.kontrol ? ' Evrak listesinin UYAP\'tan son alındığı gün: ' + h.kontrol + '.' : '') }));
        const zincirBul = {};
        adimlar.forEach(function(z) { zincirBul[z.z] = z; });
        let odakVar = false;
        if (varliklar.length) {
            ic.appendChild(e('div', { sinif: 'hz-bolum', metin: 'Araç ve taşınmazlar (' + varliklar.length + ')' }));
            varliklar.forEach(function(vk) {
                const durum = vk.durum || {};
                const ton = durum.ton || 'notr';
                const bilgi = vk.bilgi || {};
                const odakZ = (vk.gecmis || []).map(function(g) { return g.zincir; }).filter(function(id) { return id != null && d.sekme === 'haciz' && d.hz.odak === id; });
                const kart = e('div', { sinif: 'i-kart hz-kart hz-varlik' + (odakZ.length ? ' odak' : ''), 'data-grup': durum.grup || '', 'data-tur': vk.tur,
                    stil: 'box-shadow:inset 3px 0 0 var(--cu-d-' + ton + ')' });
                if (odakZ.length) odakVar = true;
                const ad = vk.tur === 'arac' ? (bilgi.plaka || vk.konu || 'Plaka bilinmiyor') + (bilgi.marka ? ' · ' + [bilgi.marka, bilgi.ticari_ad, bilgi.model_yili].filter(Boolean).join(' ') : '')
                    : (vk.konu || '') + (bilgi.nitelik ? ' · ' + bilgi.nitelik : '');
                kart.appendChild(e('div', { sinif: 'hz-kart-bas' }, [
                    e('b', { metin: vk.tur_adi + ' · ' + ad }),
                    e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-' + ton + '-zemin);color:var(--cu-d-' + ton + '-yazi)', metin: durum.etiket || '' })
                ]));
                kart.appendChild(satir('Haczimiz', { m: [durum.haciz ? 'Haciz günü ' + durum.haciz : '', durum.metin].filter(Boolean).join(' · '), ton: ton === 'bilgi' ? '' : ton }));
                if (vk.sorgu_gunu) kart.appendChild(e('div', { sinif: 'alt', metin: 'Son sorgu: ' + vk.sorgu_gunu }));
                if (vk.bilgi) kart.appendChild(vk.tur === 'arac' ? aracHacizAyrintisi(bilgi) : tasinmazHacizAyrintisi(bilgi));
                const gecmis = vk.gecmis || [];
                if (gecmis.length) {
                    kart.appendChild(e('div', { sinif: 'hz-alt-baslik', metin: 'Haciz geçmişi (' + gecmis.length + ')' }));
                    kart.appendChild(e('ul', { sinif: 'hz-gecmis' }, gecmis.map(function(g) {
                        const gt = g.ton || 'notr';
                        const z = g.zincir != null ? zincirBul[g.zincir] : null;
                        const acik = z && d.sekme === 'haciz' && d.hz.odak === z.z;
                        return e('li', { 'data-z': g.zincir != null ? String(g.zincir) : '' }, [
                            e('div', { sinif: 'ust' }, [e('b', { metin: g.gun || '—' }),
                                e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-' + gt + '-zemin);color:var(--cu-d-' + gt + '-yazi)', metin: g.durum }),
                                e('span', { sinif: 'alt', metin: g.kaynak })]),
                            g.metin ? e('div', { metin: g.metin }) : null,
                            g.ozet ? e('div', { sinif: 'alt', metin: g.ozet }) : null,
                            z ? e('details', acik ? { open: true } : {}, [e('summary', { metin: 'Haciz adımları' }), zincirKarti(z, true)]) : null
                        ]);
                    })));
                }
                if (dpIcinde) {
                    // Özet: takyidat / mahrumiyet ve geçmiş sayısı (kart kapalıyken ne kadar ayrıntı olduğu görünsün).
                    const serhSay = vk.tur === 'arac' ? (bilgi.serhler || []).length
                        : (bilgi.hisseler || []).reduce(function(t, h) { return t + (h.serhler || []).length; }, 0);
                    const ozet = [durum.haciz ? 'haciz günü ' + durum.haciz : '', serhSay ? serhSay + (vk.tur === 'arac' ? ' mahrumiyet' : ' takyidat') : '',
                        gecmis.length ? gecmis.length + ' haciz adımı' : ''].filter(Boolean).join(' · ');
                    ic.appendChild(katla(kart, 'v:' + vk.tur + ':' + (bilgi.id || bilgi.plaka || vk.konu || ''), false, ozet));
                } else ic.appendChild(kart);
            });
        }
        const oteki = adimlar.filter(function(z) { return !(z.varliklar || []).length; });
        if (varliklar.length && oteki.length) ic.appendChild(e('div', { sinif: 'hz-bolum', stil: 'margin-top:12px', metin: 'Öteki haciz adımları (' + oteki.length + ')' }));
        oteki.forEach(function(z) {
            const k = zincirKarti(z, false);
            if (k.classList.contains('odak')) odakVar = true;
            if (dpIcinde) {
                const teb = (z.tebligatlar || []).length;
                const ozet = [z.talep && z.talep.m, z.bekleme ? 'beklenen: ' + z.bekleme.ad + ' (' + z.bekleme.kalan + ')' : '', teb ? teb + ' tebligat' : '']
                    .filter(Boolean).join(' · ');
                ic.appendChild(katla(k, 'z:' + z.z, false, ozet));
            } else ic.appendChild(k);
        });
        if (dpIcinde) ic.insertBefore(katlaHepsi(ic), ic.firstChild);
        // Tıklanan adım bir kez öne kaydırılır (sonraki yeniden çizimlerde kullanıcının kaydırma yeri korunur).
        if (!d.hz.odakGosterildi && odakVar) {
            d.hz.odakGosterildi = true;
            setTimeout(function() {
                const o = ic.querySelector('.hz-kart.odak');
                if (o && o.scrollIntoView) o.scrollIntoView({ block: 'nearest' });
            }, 0);
        }
        function tonlu(x) { return x && x.m ? (x.ton ? e('b', { sinif: 'hz-adim ' + x.ton, title: x.ek || '', metin: x.m }) : e('b', { title: x.ek || '', metin: x.m })) : e('b', { sinif: 'silik', title: (x && x.ek) || '', metin: '—' }); }
        function satir(ad, x) { return e('div', { sinif: 'sat' }, [e('span', { metin: ad }), tonlu(x)]); }
        // Bir haciz adımının (zincirin) kartı. `ic_ice`: araç / taşınmaz geçmişinin içinde (başlıkta tür tekrarlanmaz).
        function zincirKarti(z, ic_ice) {
            const ton = z.ton || 'notr';
            const odak = !ic_ice && d.sekme === 'haciz' && d.hz.odak === z.z;
            const kart = e('div', { sinif: 'i-kart hz-kart' + (odak ? ' odak' : ''), 'data-grup': z.grup, 'data-z': String(z.z), stil: 'box-shadow:inset 3px 0 0 var(--cu-d-' + ton + ')' });
            kart.appendChild(e('div', { sinif: 'hz-kart-bas' }, [
                e('b', { metin: z.tur_adi + (z.konu && z.konu.m ? ' · ' + z.konu.m : '') }),
                e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-' + ton + '-zemin);color:var(--cu-d-' + ton + '-yazi)', metin: z.grup_etiket })
            ]));
            if ((z.konular || []).length > 3) kart.appendChild(e('div', { sinif: 'alt', metin: z.konular.join(' · ') }));
            kart.appendChild(satir('Talep / karar', z.talep));
            if (z.gerekce) kart.appendChild(e('div', { sinif: 'hz-gerekce', metin: 'Gerekçe: ' + z.gerekce }));
            kart.appendChild(satir('İşlem', z.islem));
            kart.appendChild(satir('Sonuç', z.sonuc));
            if (z.son_gun && z.son_gun.m) kart.appendChild(satir('Haczin son günü', z.son_gun));
            if (z.bekleme) {
                kart.appendChild(satir('Beklenen', { m: z.bekleme.ad + ' · son gün ' + z.bekleme.son + ' · ' + z.bekleme.kalan, ton: z.bekleme.ton || (z.bekleme.grup === 'surede' ? '' : 'bekle'),
                    ek: z.bekleme.grup_etiket + ' (başlangıç ' + z.bekleme.baslangic + ')' }));
            }
            if ((z.yazilar || []).length) {
                kart.appendChild(e('div', { sinif: 'hz-alt-baslik', metin: 'Evraklar (' + z.yazilar.length + ')' }));
                kart.appendChild(e('ul', { sinif: 'hz-evraklar' }, z.yazilar.map(function(y) {
                    return e('li', {}, [e('span', { sinif: 'alt', metin: (y.gun || '—') + ' ' }), y.tur + (y.kaldirma ? ' (kaldırma)' : '')]);
                })));
            }
            if ((z.tebligatlar || []).length) {
                kart.appendChild(e('div', { sinif: 'hz-alt-baslik', metin: 'Tebligatlar (' + z.tebligatlar.length + ' muhatap)' }));
                // Dar kartta muhatap adı üstte, tebliğ sonucu ve cevap altında (üç sütunlu tablo adı harf harf bölüyordu).
                const liste = function(ts) {
                    return e('ul', { sinif: 'hz-tebler' }, ts.map(function(t) {
                        return e('li', {}, [
                            e('div', { sinif: 'hz-muhatap', metin: t.muhatap || '—' }),
                            e('div', {}, [e('span', { sinif: 'hz-adim ' + (t.ton || ''), metin: t.sonuc }), ' · ',
                                t.cevap ? e('span', { sinif: t.hesap ? 'hz-adim iyi' : '', metin: 'cevap ' + t.cevap }) : e('span', { sinif: 'alt', metin: 'cevap yok' })])
                        ]);
                    }));
                };
                // Uzun listede (bir yazı 50'den çok bankaya gidebiliyor) dikkat isteyenler açık kalır: hesap bildiren, iade
                // dönen, sonucu ya da cevabı bekleyen. Tebliğ edilip cevabı gelmiş ötekiler katlanır.
                const dikkat = z.tebligatlar.filter(function(t) { return t.hesap || t.ton !== 'iyi' || !t.cevap; });
                if (z.tebligatlar.length <= 6 || dikkat.length === z.tebligatlar.length) {
                    kart.appendChild(liste(z.tebligatlar));
                } else {
                    if (dikkat.length) kart.appendChild(liste(dikkat));
                    const kalan = z.tebligatlar.filter(function(t) { return dikkat.indexOf(t) < 0; });
                    kart.appendChild(e('details', { sinif: 'hz-katli' }, [
                        e('summary', { metin: dikkat.length ? 'Cevabı gelen öteki ' + kalan.length + ' muhatap' : kalan.length + ' muhatabın hepsine tebliğ edildi, cevapları geldi' }),
                        liste(kalan)
                    ]));
                }
            }
            if ((z.cevaplar || []).length) {
                kart.appendChild(e('div', { sinif: 'hz-alt-baslik', metin: 'Tebligata bağlanamayan cevaplar: ' + z.cevaplar.map(function(g) { return g || '—'; }).join(', ') }));
            }
            return kart;
        }
    }

    function gecmisCiz(ic, g) {
        if (!g.length) { ic.appendChild(e('div', { sinif: 'i-bilgi', metin: 'Henüz kayıtlı durum değişikliği yok.' })); return; }
        g.forEach(function(o) {
            ic.appendChild(e('div', { sinif: 'i-olay' }, [
                e('div', { sinif: 'alt', metin: gunMetni(o.zaman) + o.zaman.slice(10) + ' · ' + o.tur_etiket + ' · ' + o.kaynak_etiket }),
                o.taraf ? e('div', { stil: 'font-weight:600', metin: o.taraf }) : null,
                e('div', {}, [o.eski ? e('span', { sinif: 'alt', metin: o.eski + '  →  ' }) : null, o.yeni || '—']),
                o.aciklama ? e('div', { sinif: 'alt', metin: o.aciklama }) : null
            ]));
        });
    }

    function kunyeCiz(ic, v) {
        const k = v.kunye, t = v.takip;
        const satir = function(a, b) { return e('div', { sinif: 'sat' }, [e('span', { metin: a }), e('b', { metin: b || '—' })]); };
        ic.appendChild(e('div', { sinif: 'i-kart' }, [
            satir('Birim', k.birim), satir('Dosya no', k.dosya_no), satir('Dosya türü', k.tur), satir('UYAP durumu', k.durum),
            satir('Açılış', gunMetni(k.acilis_tarihi)), satir('UYAP\'tan son alınma', k.son_guncelleme)
        ]));
        ic.appendChild(e('div', { sinif: 'bolum', metin: 'Takip' }));
        const takipAdi = function(ad, kod) { return ad || (kod ? 'Kod ' + kod + ' (adı UYAP\'tan alınmadı)' : '—'); };
        ic.appendChild(e('div', { sinif: 'i-kart' }, t.okundu ? [
            satir('Takip türü', takipAdi(t.turu_ad, t.turu)),
            satir('Takip yolu', takipAdi(t.yolu_ad, t.yolu)),
            satir('Takip şekli', takipAdi(t.sekli_ad, t.sekli)),
            satir('Kesinleşme süresi', t.kesinlesme_yok || (t.kesinlesme_suresi_gun ? t.kesinlesme_suresi_gun + ' gün' + (t.kural ? ' (' + t.kural + ')' : '') : 'Tanımlı değil')),
            t.kesinlesme_yok ? null : satir('İtiraz', (t.itiraz_gun ? t.itiraz_gun + ' gün, ' : '') + (t.itiraz_durdurur === false ? 'takibi durdurmaz' : 'takibi durdurur') + (t.dayanak ? ' — ' + t.dayanak : '')),
            satir('Alacak toplamı', t.alacak_toplam), satir('Vekalet ücreti', t.vekalet_ucreti), satir('Tahsil harcı', t.tahsil_harci),
            t.okunma ? satir('Takip türü UYAP\'tan alındı', gunMetni(t.okunma) + t.okunma.slice(10))
                     : e('div', { sinif: 'alt', stil: 'margin-top:6px', metin: 'Adlar için üstteki "Dosyayı UYAP\'tan al" ile takip türünü yeniden alın.' })
        ] : [e('div', { sinif: 'alt', metin: k.talimat ? 'Talimat dosyası: kesinleşme yok (esas dosyada izlenir); takip türü sorulmaz.'
                                                       : 'Takip türü henüz UYAP\'tan alınmadı. Üstteki "Dosyayı UYAP\'tan al" ile alınır.' })]));
        // İşlem durumu (büronun kendi işareti)
        const sec = e('select', {}, [['aktif', 'Aktif - işlem yapılabilir'], ['pasif', 'Pasif - işlem yapma'], ['beklemede', 'Beklemede']].map(function(o) {
            const op = e('option', { value: o[0], metin: o[1] }); if (k.islem_durumu === o[0]) op.selected = true; return op;
        }));
        const not = e('input', { type: 'text', placeholder: 'Not / gerekçe', value: k.islem_durumu_notu || '', stil: 'flex:1;min-width:140px' });
        const bitis = e('input', { type: 'date', value: k.bekleme_bitis || '', title: 'Bekleme bitişi (yalnız Beklemede)' });
        ic.appendChild(e('div', { sinif: 'bolum', metin: 'Dosyanın işlem durumu' }));
        ic.appendChild(e('div', { sinif: 'i-form' }, [sec, bitis, not, e('button', { sinif: 'i-d ana', metin: 'Kaydet', onclick: async function() {
            try { await istek('islem_durumu', { dosya: k.id, durum: sec.value, notu: not.value, bekleme_bitis: bitis.value || null }); bildir('Kaydedildi.', 'tamam'); seciliyiTazele(); }
            catch (x) { bildir(x.message, 'hata'); }
        } })]));
        imzalayanCiz(ic, k.id);
    }
    // "İmzalayan avukat" (çok avukatlı oturum, 14.12.2026): dosyada birden çok avukatımız vekilse talepleri hangisinin
    // imzalayacağı seçilir (dosya.imzalayan_avukat_id). Seçilmemişse gönderimden önce sorulur; toplu işlerde bu dosya
    // atlanır (nedeni raporda). Tek avukatlı büroda bölüm yok.
    async function imzalayanCiz(ic, dosya) {
        if (!window.CU || !window.CU.avukat) return;
        const v = await window.CU.avukat.liste();
        if (!v || !v.avukatlar || v.avukatlar.length < 2) return;
        let b;
        try { b = await istek('dosya_avukat?dosya=' + encodeURIComponent(dosya)); } catch (x) { return; }
        if (!b || !b.bagli || !ic.isConnected) return;
        const yer = e('div', {});
        ic.appendChild(e('div', { sinif: 'bolum', metin: 'Avukat' }));
        ic.appendChild(yer);
        if (!b.bagli.length) {
            yer.appendChild(e('div', { sinif: 'alt', metin: 'Dosyanın avukatı henüz bilinmiyor: dosya listesi avukatlarla UYAP\'tan alınınca dolar.' }));
            return;
        }
        if (b.bagli.length === 1) {
            yer.appendChild(e('div', { sinif: 'i-form' }, [avukatCipi(b.bagli[0]), e('span', { metin: b.bagli[0].etiket + ' — talepler bu avukatla imzalanır.' })]));
            return;
        }
        const sec = e('select', { 'aria-label': 'İmzalayan avukat' }, [e('option', { value: '', metin: 'Seçilmedi — gönderimden önce sorulur' })].concat(b.bagli.map(function(a) {
            const op = e('option', { value: String(a.id), metin: a.etiket + (a.izinli === false ? ' (yetkiniz yok)' : ''), disabled: a.izinli === false });
            if (b.imzalayan === a.id) op.selected = true;
            return op;
        })));
        sec.addEventListener('change', async function() {
            try {
                await istek('imzalayan', { dosya: dosya, avukat: sec.value ? Number(sec.value) : null });
                bildir(sec.value ? 'İmzalayan avukat kaydedildi.' : 'İmzalayan seçimi kaldırıldı.', 'tamam');
            } catch (x) { bildir(x.message, 'hata'); }
        });
        yer.appendChild(e('div', { sinif: 'i-form' }, [e('span', { metin: 'İmzalayan avukat' }), sec]));
        yer.appendChild(e('div', { sinif: 'alt', metin: 'Bu dosyada birden çok avukatımız vekil: ' + b.bagli.map(function(a) { return a.etiket; }).join(', ') + '.' }));
    }

    // ── Avukat sütunu (çok avukatlı oturum, 14.12.2026) ──
    // Liste yanıtı `avukat_cipleri` ({kimlik: {kisa, renk, etiket}}) ve satırda `avukatlar` (kimlikler) taşır. Sütun yalnız
    // büroda birden çok avukat varken görünür (`coklu_avukat`). Birden çok avukatlı satırda her biri ayrı çip.
    function avukatSutunu(l) { return !!(l && l.coklu_avukat); }
    // Listenin görünen sütunları: "Avukat" sütunu yalnız birden çok avukat varken (Kesinleştirme, Sorgu, Haciz, Taleplerim).
    function gorunenSutunlar(sutunlar, l) { return sutunlar.filter(function(c) { return !c.avukat || avukatSutunu(l); }); }
    function avukatCipi(a) {
        if (window.CU && window.CU.avukat) return window.CU.avukat.rozet(a);
        return e('span', { sinif: 'cu-av-rozet', stil: 'background:' + ((a && a.renk) || '#777'), title: (a && a.etiket) || '', metin: (a && a.kisa) || '?' });
    }
    function avukatHucresi(idler, l) {
        const harita = (l && l.avukat_cipleri) || {};
        const liste = (idler || []).map(function(i) { return harita[String(i)]; }).filter(Boolean);
        if (!liste.length) return e('td', {}, [e('span', { sinif: 'silik', metin: '—', title: 'Dosyanın avukatı henüz bilinmiyor (dosya listesini her avukatla UYAP\'tan alınca dolar)' })]);
        return e('td', { sinif: 'avukat', title: liste.map(function(a) { return a.etiket; }).join(', ') },
            liste.map(function(a) { const c = avukatCipi(a); c.style.marginRight = '3px'; return c; }));
    }

    // ── Dosya Listesi (20.11.2026; kullanıcı notu Desktop\süreçler\dosya listesi sekmesi.md) ──
    // Dosya başına bir satır (src/icra_dosyalar.rs). Başlığa tıklayınca küçük süzgeç penceresi açılır: metin kutusu
    // (yazınca içinde geçenler), sıralama ve onay kutulu değerler (Türkçe alfabetik, sayılar sayı olarak). İcra
    // dairesinde "Tümünü seç"in altında daire grupları (Banka, Abonelik, Merkezi Takip, Gayrimenkul Satış): adında o
    // kelime geçen daireleri birlikte seçer / çıkarır (kullanıcı kararı 20.11.2026: ayrı hızlı filtre yok).
    // Süzgeç dili sunucuyla aynı: düz yazı = içinde geçen, "=" + değerler = seçilenler, "!" + değerler = hariç.
    // Düğmeler toplu taramayı (icra_guncelle.rs) başlatır; takip türü ve taraf güncellemesi yalnız süzülen dosyalara.
    const DL_SUTUN = [
        { ad: 'İcra Dairesi', k: 'birim', s: 'birim' },
        { ad: 'Dosya No', k: 'dosya_no', s: 'dosya_no' },
        // UYAP dosya türü: İcra Dosyası, İcra Dosyası (MTS'den), MTS, Talimat Dosyası, İflas Dosyası … (21.11.2026)
        { ad: 'Dosya Türü', k: 'dosya_tur', s: 'dosya_tur' },
        { ad: 'Alacaklı', k: 'alacakli', s: 'alacakli' },
        { ad: 'Borçlu', k: 'borclu', s: 'borclu' },
        { ad: 'Tarafımız', k: 'rol', s: 'rol', kodlu: true },
        // Dosyada vekil olan avukatlarımız (çok avukatlı oturum, 14.12.2026): renkli kısaltma çipi; yalnız birden çok
        // avukat varken görünür (avukatSutunu).
        { ad: 'Avukat', k: 'avukat', s: 'avukat', kodlu: true, avukat: true },
        // Büro durumu (aktif / pasif / beklemede) ve borçluların özel durumu (itiraz, vefat, vasi, konkordato, iflas…; 05.12.2026)
        { ad: 'Büro durumu', k: 'buro_durum', s: 'buro_durum', kodlu: true },
        { ad: 'Özel durum', k: 'ozel', s: 'ozel', kodlu: true },
        { ad: 'Takip Türü', k: 'takip_turu', s: 'takip_turu' },
        { ad: 'Takip Yolu', k: 'takip_yolu', s: 'takip_yolu' },
        { ad: 'Takip Şekli', k: 'takip_sekli', s: 'takip_sekli' },
        { ad: 'Açılış', s: 'acilis', tarih: true },
        { ad: 'Kapanış', s: 'kapanis', tarih: true, kapali: true }
    ];
    // trKucuk: Türkçe harfler sadeleşmiş küçük harf ("satış" → "satis").
    const DL_GRUPLAR = [
        ['Banka', function(m) { return m.indexOf('banka') >= 0; }],
        ['Abonelik', function(m) { return m.indexOf('abonelik') >= 0; }],
        ['Merkezi Takip (MTS)', function(m) { return m.indexOf('merkezi takip') >= 0 || /(^|[^a-z])mts([^a-z]|$)/.test(m); }],
        ['Gayrimenkul Satış', function(m) { return m.indexOf('gayrimenkul') >= 0 || m.indexOf('satis') >= 0; }]
    ];
    const DL_ROL_RENK = { alacakli: 'var(--i-vurgu-koyu)', borclu: '#c06a2f', diger_alacakli: '#7a5fb0', ucuncu: '#3f7fa3', diger: '#8a877e' };
    const DL_DURUMLAR = [['acik', 'Açık'], ['kapali', 'Kapalı'], ['', 'Tümü']];
    // Büro durumu ve özel durumlu dosyalar (05.12.2026): seçim bu bilgisayarda hatırlanır. "İşlemde" = pasif olmayanlar.
    const DL_BURO = [['aktif', 'İşlemde'], ['pasif', 'Pasif'], ['', 'Tümü']];
    const DL_OZEL_G = [['', 'Göster'], ['gizle', 'Gizle'], ['yalniz', 'Yalnız bunlar']];
    function dlYerel(k, varsayilan) { try { const v = localStorage.getItem('cu-dl-' + k); return v === null ? varsayilan : v; } catch (x) { return varsayilan; } }
    function dlYerelYaz(k, v) { try { localStorage.setItem('cu-dl-' + k, v); } catch (x) {} }
    const trSirala = new Intl.Collator('tr', { numeric: true, sensitivity: 'base' });
    // Sütunu olmayan kodlu süzgeçler: dosya yılı (Dosya No süzgecinin içinde) ve açılış / kapanış gününün yılı ve ayı
    // (tarih kutularının yanındaki "Yıl / ay" seçimi). Değerler: yıl "2025", ay "1"…"12"; birden çok seçim satır sonuyla.
    const DL_YIL = { ad: 'Dosya yılı', k: 'yil', kodlu: true };
    const DL_YILAY = {
        acilis_yil: { ad: 'Açılış yılı', k: 'acilis_yil', kodlu: true }, acilis_ay: { ad: 'Açılış ayı', k: 'acilis_ay', kodlu: true },
        kapanis_yil: { ad: 'Kapanış yılı', k: 'kapanis_yil', kodlu: true, kapali: true }, kapanis_ay: { ad: 'Kapanış ayı', k: 'kapanis_ay', kodlu: true, kapali: true }
    };
    const AY_ADLARI = ['Ocak', 'Şubat', 'Mart', 'Nisan', 'Mayıs', 'Haziran', 'Temmuz', 'Ağustos', 'Eylül', 'Ekim', 'Kasım', 'Aralık'];
    // Sıralanabilir süzgeçler (Süzgeçler penceresi): sütunlar + yıl + yıl / ay.
    const DL_SUZGECLER = DL_SUTUN.filter(function(c) { return c.k; }).concat([DL_YIL, DL_YILAY.acilis_yil, DL_YILAY.acilis_ay, DL_YILAY.kapanis_yil, DL_YILAY.kapanis_ay]);
    function dlFiltreBos() {
        const f = { durum: 'acik', buro: dlYerel('buro', 'aktif'), ozel_g: dlYerel('ozel_g', ''), acilis_bas: '', acilis_son: '', kapanis_bas: '', kapanis_son: '', sirala: '', yon: 'artan', sayfa: 1, sira: [] };
        DL_SUZGECLER.forEach(function(c) { f[c.k] = ''; });
        return f;
    }
    // acik: süzgeç penceresi açık sütun (k ya da s; "acilis_ya" / "kapanis_ya": yıl-ay penceresi; "suzgecler": süzgeç
    // sırası); yazi: penceredeki metin; onay: başlatılmayı bekleyen güncelleme.
    d.dl = { filtre: dlFiltreBos(), liste: null, acik: null, yazi: '', onay: null, cizimImzasi: '',
             sutun: DL_SUTUN, suzgecler: DL_SUZGECLER, bos: dlFiltreBos };
    // Süzgeç işlevleri (başlık pencereleri, Süzgeçler, yıl / ay, sıralama) etkin sekmenin listesiyle çalışır: Dosya
    // Listesi (d.dl) ya da Kesinleştirme (d.ks; 22.11.2026). Her liste kendi sütunlarını, süzgeçlerini ve boş süzgecini taşır.
    function D() { return d.sekme === 'kesin' ? d.ks : d.sekme === 'sorgu' ? (d.sg.alt ? sgtDurum(d.sg.alt) : d.sg) : d.sekme === 'haciz' ? hzDurum(d.hz.gorunum) : d.dl; }
    let dlAraZaman = null;
    // Süzgeç uygulanıyor mu (kapanış süzgeçleri yalnız "Kapalı"da).
    function dlEtkin(c) { const f = D().filtre; return !!f[c.k] && !(c.kapali && f.durum !== 'kapali'); }
    // Süzgeç sırası: yeni konan süzgeç sona eklenir, kaldırılan çıkar (sunucu: bir süzgecin seçenekleri yalnız
    // kendinden önceki süzgeçlere uyan dosyalardan gelir).
    function dlSiraEsitle() {
        const f = D().filtre;
        f.sira = (f.sira || []).filter(function(k, i, a) { const c = D().suzgecler.find(function(x) { return x.k === k; }); return c && dlEtkin(c) && a.indexOf(k) === i; });
        D().suzgecler.forEach(function(c) { if (dlEtkin(c) && f.sira.indexOf(c.k) < 0) f.sira.push(c.k); });
        return f.sira;
    }
    function dlSorgusu(sayfasiz) {
        const f = D().filtre, s = {};
        ['durum', 'buro', 'ozel_g', 'acilis_bas', 'acilis_son', 'sirala', 'yon'].forEach(function(k) { if (f[k]) s[k] = f[k]; });
        if (f.durum === 'kapali') ['kapanis_bas', 'kapanis_son'].forEach(function(k) { if (f[k]) s[k] = f[k]; });
        D().suzgecler.forEach(function(c) { if (dlEtkin(c)) s[c.k] = f[c.k]; });
        const sira = dlSiraEsitle();
        if (sira.length > 1) s.sira = sira.join(',');
        if (!sayfasiz) { s.sayfa = String(f.sayfa); s.boyut = '100'; }
        if (d.secListe) s.liste = String(d.secListe);
        // "Bu güncellemede değişenler" (1.12.2026): yalnız Dosya Listesi'nde.
        if (d.sekme === 'dosyalar' && d.dl.guncelleme) s.guncelleme = String(d.dl.guncelleme.id);
        return new URLSearchParams(s).toString();
    }
    function dlSutunBul(id) { return D().sutun.find(function(c) { return (c.k || c.s) === id; }); }
    // Sütun süzgecinin hâli: hariç mi, listedeki değerler, düz yazı.
    function dlSecim(c) {
        const v = D().filtre[c.k] || '';
        if (v.charAt(0) === '!') { const r = v.slice(1); return { haric: true, liste: r === '' ? [] : r === '\n' ? [''] : r.split('\n'), yazi: '' }; }
        if (c.kodlu) return { haric: false, liste: v ? v.split('\n') : [], yazi: '' };
        if (v.charAt(0) === '=') return { haric: false, liste: v.slice(1).split('\n'), yazi: '' };
        return { haric: false, liste: [], yazi: v };
    }
    function dlAcikMi(sec, deger) { return sec.haric ? sec.liste.indexOf(deger) < 0 : sec.liste.indexOf(deger) >= 0; }
    function dlUygula(k, v) {
        clearTimeout(dlAraZaman);
        D().filtre[k] = v;
        D().filtre.sayfa = 1;
        yukle();
    }
    // Değerleri işaretler (ac) ya da işaretini kaldırır. "Hariç" kipte işaretsiz = hariç listesinde.
    function dlDegistir(c, degerler, ac) {
        const sec = dlSecim(c);
        const liste = sec.liste.slice();
        const listede = ac !== sec.haric;
        degerler.forEach(function(x) {
            const i = liste.indexOf(x);
            if (listede && i < 0) liste.push(x);
            if (!listede && i >= 0) liste.splice(i, 1);
        });
        let v;
        if (sec.haric) v = '!' + (liste.length === 1 && liste[0] === '' ? '\n' : liste.join('\n'));
        else v = liste.length ? (c.kodlu ? '' : '=') + liste.join('\n') : '';
        dlUygula(c.k, v);
    }
    function huni() {
        const ns = 'http://www.w3.org/2000/svg';
        const s = document.createElementNS(ns, 'svg');
        [['width', '13'], ['height', '13'], ['viewBox', '0 0 24 24'], ['fill', 'none'], ['stroke', 'currentColor'], ['stroke-width', '2'],
         ['stroke-linecap', 'round'], ['stroke-linejoin', 'round'], ['aria-hidden', 'true']].forEach(function(a) { s.setAttribute(a[0], a[1]); });
        const p = document.createElementNS(ns, 'path');
        p.setAttribute('d', 'M3 5h18l-7 8v6l-4 2v-8z');
        s.appendChild(p);
        return s;
    }
    function dlAcilirKaldir() { if (!kok) return; const a = kok.querySelector('.i-dlp'); if (a) a.remove(); }
    function dlKapat() { clearTimeout(dlAraZaman); D().acik = null; D().yazi = ''; dlAcilirKaldir(); }
    // c: sütun ya da pencere kimliği ("acilis_ya", "kapanis_ya", "suzgecler").
    function dlAc(c) {
        const id = typeof c === 'string' ? c : (c.k || c.s);
        if (D().acik === id) { dlKapat(); return; }
        D().acik = id;
        D().yazi = typeof c !== 'string' && c.k ? dlSecim(c).yazi : '';
        dlAcilirCiz(true);
    }
    // Penceredeki değer listesi: Türkçe alfabetik; yazılan metne göre daralır.
    function dlListeDoldur(c, liste) {
        bos(liste);
        const l = D().liste;
        const sec = dlSecim(c);
        const hepsi = ((l && l.secenekler && l.secenekler[c.k]) || []).slice();
        sec.liste.forEach(function(x) {
            if (!hepsi.some(function(o) { return o.deger === x; })) hepsi.push({ deger: x, etiket: x || '(boş)', adet: null });
        });
        hepsi.sort(function(a, b) { return trSirala.compare(a.etiket, b.etiket); });
        const aranan = trKucuk(D().yazi).split(/\s+/).filter(Boolean);
        const gorunen = hepsi.filter(function(o) { const m = trKucuk(o.etiket); return aranan.every(function(a) { return m.indexOf(a) >= 0; }); });
        const kutucuk = function(on, ad, adet, fn, sinif, pasif) {
            const k = e('input', { type: 'checkbox', disabled: !!pasif });
            k.checked = on;
            k.addEventListener('change', fn);
            return e('label', { sinif: (sinif || '') + (pasif ? ' pasif' : '') },
                [k, e('span', { sinif: 'ad', metin: ad }), adet == null ? null : e('span', { sinif: 'adet', metin: String(adet) })]);
        };
        if (!aranan.length && hepsi.length > 1) {
            const tumu = sec.haric && !sec.liste.length;
            liste.appendChild(kutucuk(tumu, 'Tümünü seç', null, function() { dlUygula(c.k, tumu ? '' : '!'); }, 'grup'));
            if (c.k === 'birim') {
                DL_GRUPLAR.forEach(function(gr) {
                    const uyanlar = hepsi.filter(function(o) { return gr[1](trKucuk(o.deger)); }).map(function(o) { return o.deger; });
                    const on = uyanlar.length > 0 && uyanlar.every(function(x) { return dlAcikMi(sec, x); });
                    liste.appendChild(kutucuk(on, gr[0], uyanlar.length ? uyanlar.length + ' daire' : 'yok',
                        function() { dlDegistir(c, uyanlar, !on); }, 'grup', !uyanlar.length));
                });
            }
            liste.appendChild(e('div', { sinif: 'ayrac' }));
        }
        gorunen.forEach(function(o) {
            const on = dlAcikMi(sec, o.deger);
            liste.appendChild(kutucuk(on, o.etiket, o.adet, function() { dlDegistir(c, [o.deger], !on); }));
        });
        if (!gorunen.length) liste.appendChild(e('div', { sinif: 'yok', metin: hepsi.length ? 'Yazdığınıza uyan değer yok.' : 'Bu ölçütlerde değer yok.' }));
        const sinir = l && l.secenek_siniri;
        if (sinir && hepsi.length >= sinir) liste.appendChild(e('div', { sinif: 'yok', metin: 'En çok kullanılan ' + sinir + ' değer gösteriliyor; diğerleri için yazın.' }));
    }
    // Pencereyi düğmenin altına yerleştirir (ekrana sığdırarak).
    function dlKonumla(kutu, dugme, giris, odakla) {
        kok.appendChild(kutu);
        const r = dugme.getBoundingClientRect(), g = kutu.getBoundingClientRect();
        kutu.style.left = Math.max(8, Math.min(r.left, window.innerWidth - g.width - 8)) + 'px';
        kutu.style.top = (r.bottom + 4) + 'px';
        const altta = window.innerHeight - r.bottom - 12;
        if (g.height > altta) { kutu.style.maxHeight = Math.max(220, altta) + 'px'; kutu.style.overflow = 'auto'; }
        if (giris && odakla) { giris.focus(); if (giris.setSelectionRange) giris.setSelectionRange(giris.value.length, giris.value.length); }
    }
    // Kodlu değerlerin düğme ızgarası (yıllar, aylar): basınca seçilir / seçim kalkar; adet küçük yazıyla.
    function dlIzgara(c, degerler, etiket) {
        const sec = dlSecim(c);
        return e('div', { sinif: 'izgara', role: 'group', 'aria-label': c.ad }, degerler.map(function(o) {
            const on = sec.liste.indexOf(o.deger) >= 0 && !sec.haric;
            return e('button', { type: 'button', sinif: 'i-d kucuk' + (on ? ' on' : '') + (o.adet === 0 ? ' bos' : ''), 'aria-pressed': on ? 'true' : 'false',
                title: (etiket ? etiket(o.deger) : o.deger) + (o.adet != null ? ' · ' + sayi(o.adet) + ' dosya' : ''),
                onclick: function() { dlDegistir(c, [o.deger], !on); } },
                [e('span', { metin: etiket ? etiket(o.deger) : o.deger }), o.adet != null ? e('small', { metin: sayi(o.adet) }) : null]);
        }));
    }
    function dlSecenekAdet(k) {
        const m = {};
        ((D().liste && D().liste.secenekler && D().liste.secenekler[k]) || []).forEach(function(o) { m[o.deger] = o.adet; });
        return m;
    }
    // Yıllar: seçenekler (adetli) + seçili olup listede kalmayanlar; yeniden eskiye.
    function dlYillar(c) {
        const adet = dlSecenekAdet(c.k);
        const yillar = Object.keys(adet).filter(function(y) { return y; });
        dlSecim(c).liste.forEach(function(y) { if (y && yillar.indexOf(y) < 0) yillar.push(y); });
        yillar.sort(function(a, b) { return Number(b) - Number(a); });
        return yillar.map(function(y) { return { deger: y, adet: adet[y] == null ? 0 : adet[y] }; });
    }
    function ayEtiketi(a) { return AY_ADLARI[Number(a) - 1] || a; }
    // "Yıl / ay" penceresi (açılış ya da kapanış): önce yıllar, sonra aylar; yalnız ay da seçilebilir (her yılın o ayı).
    function dlYilAyCiz(onEk, dugme, odakla) {
        const cy = DL_YILAY[onEk + '_yil'], ca = DL_YILAY[onEk + '_ay'];
        const ad = onEk === 'acilis' ? 'Açılış' : 'Kapanış';
        const kutu = e('div', { sinif: 'i-dlp i-dlp-genis', role: 'dialog', 'aria-label': ad + ' yılı ve ayı' });
        const yillar = dlYillar(cy);
        const ayAdet = dlSecenekAdet(ca.k);
        kutu.appendChild(e('div', { sinif: 'bolum' }, [e('b', { metin: ad + ' yılı' }),
            yillar.length ? dlIzgara(cy, yillar) : e('div', { sinif: 'yok', metin: 'Bu ölçütlerde ' + ad.toLocaleLowerCase('tr-TR') + ' günü olan dosya yok.' })]));
        kutu.appendChild(e('div', { sinif: 'bolum' }, [e('b', { metin: ad + ' ayı' }),
            dlIzgara(ca, AY_ADLARI.map(function(x, i) { const k = String(i + 1); return { deger: k, adet: ayAdet[k] == null ? 0 : ayAdet[k] }; }), ayEtiketi),
            e('div', { sinif: 'yok', metin: 'Yıl seçmeden ay seçerseniz her yılın o ayı gelir (örn. bütün Mart ayları).' })]));
        const f = D().filtre;
        kutu.appendChild(e('div', { sinif: 'alt-cubuk' }, [
            e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Temizle', disabled: !(f[cy.k] || f[ca.k]),
                onclick: function() { f[cy.k] = ''; f[ca.k] = ''; f.sayfa = 1; yukle(); } }),
            e('button', { sinif: 'i-d ana', type: 'button', metin: 'Tamam', stil: 'padding:5px 16px', onclick: dlKapat })
        ]));
        dlKonumla(kutu, dugme, kutu.querySelector('button'), odakla);
    }
    // Etkin süzgeçlerin okunur özeti: [{k, ad, metin}] (sırayla). Tarih aralıkları sabit en üstte (sıralanmaz).
    function dlDegerEtiketi(c, deger) {
        if (c.k === 'acilis_ay' || c.k === 'kapanis_ay') return deger ? ayEtiketi(deger) : '(tarihsiz)';
        const o = ((D().liste && D().liste.secenekler && D().liste.secenekler[c.k]) || []).find(function(x) { return x.deger === deger; });
        return o ? o.etiket : (deger || '(boş)');
    }
    function dlSuzgecOzeti(c) {
        const sec = dlSecim(c);
        if (sec.yazi) return '“' + sec.yazi + '” geçen';
        const adlar = sec.liste.map(function(x) { return dlDegerEtiketi(c, x); });
        const metin = adlar.join(', ');
        const kisa = metin.length > 60 ? adlar[0] + ' ve ' + (adlar.length - 1) + ' değer daha' : metin;
        return sec.haric ? (adlar.length ? 'tümü, hariç: ' + kisa : 'tümü') : kisa;
    }
    function dlTarihSuzgecleri() {
        const f = D().filtre, out = [];
        [['acilis', 'Açılış tarihi'], ['kapanis', 'Kapanış tarihi']].forEach(function(a) {
            if (a[0] === 'kapanis' && f.durum !== 'kapali') return;
            const b = f[a[0] + '_bas'], s = f[a[0] + '_son'];
            if (b || s) out.push({ ad: a[1], metin: (b ? gunMetni(b) : '…') + ' – ' + (s ? gunMetni(s) : '…'),
                kaldir: function() { f[a[0] + '_bas'] = ''; f[a[0] + '_son'] = ''; } });
        });
        return out;
    }
    function dlSuzgecKaldir(k) { const f = D().filtre; f[k] = ''; f.sira = (f.sira || []).filter(function(x) { return x !== k; }); f.sayfa = 1; yukle(); }
    function dlSiraTasi(k, hedef) {
        const sira = dlSiraEsitle().slice();
        const i = sira.indexOf(k);
        if (i < 0 || hedef < 0 || hedef >= sira.length || hedef === i) return;
        sira.splice(i, 1);
        sira.splice(hedef, 0, k);
        D().filtre.sira = sira;
        yukle();
    }
    // Süzgeçler penceresi: etkin süzgeçler sırayla; ✕ ile kaldırılır, sürükleyerek (ya da ↑ ↓) yeri değişir. Üstteki
    // süzgeç alttakini kapsar: alttakinin seçenekleri yalnız üstündekilere uyan dosyalardan gelir.
    function dlSuzgeclerCiz(dugme, odakla) {
        const kutu = e('div', { sinif: 'i-dlp i-dlp-genis', role: 'dialog', 'aria-label': 'Süzgeçler' });
        const tarihler = dlTarihSuzgecleri();
        const sira = dlSiraEsitle();
        kutu.appendChild(e('div', { sinif: 'yok', stil: 'padding:0 2px', metin: sira.length > 1
            ? 'Üstteki süzgeç alttakini kapsar: bir süzgeç açıldığında seçenekleri yalnız üstündeki süzgeçlere uyan dosyalardan gelir. Yerini değiştirmek için sürükleyin.'
            : 'Sütun başlıklarından süzgeç koydukça burada sırayla listelenir.' }));
        const liste = e('div', { sinif: 'sira', role: 'list' });
        tarihler.forEach(function(t) {
            liste.appendChild(e('div', { sinif: 'sat sabit', role: 'listitem', title: 'Tarih aralığı her zaman en üstte uygulanır' }, [
                e('span', { sinif: 'tut', metin: '•', 'aria-hidden': 'true' }), e('span', { sinif: 'ad' }, [e('span', { metin: t.ad + ': ' }), e('b', { metin: t.metin })]),
                e('button', { type: 'button', sinif: 'x', metin: '✕', title: t.ad + ' süzgecini kaldır', 'aria-label': t.ad + ' süzgecini kaldır',
                    onclick: function() { t.kaldir(); D().filtre.sayfa = 1; yukle(); } })]));
        });
        let surukle = null;
        sira.forEach(function(k, i) {
            const c = D().suzgecler.find(function(x) { return x.k === k; });
            const sat = e('div', { sinif: 'sat', role: 'listitem', draggable: 'true', 'data-k': k }, [
                e('span', { sinif: 'tut', metin: '⋮⋮', title: 'Sürükleyerek yerini değiştirin', 'aria-hidden': 'true' }),
                e('span', { sinif: 'no', metin: String(i + 1) + '.' }),
                e('span', { sinif: 'ad' }, [e('span', { metin: c.ad + ': ' }), e('b', { metin: dlSuzgecOzeti(c) })]),
                e('button', { type: 'button', sinif: 'ok', metin: '↑', disabled: i === 0, title: 'Yukarı taşı', 'aria-label': c.ad + ' süzgecini yukarı taşı',
                    onclick: function() { dlSiraTasi(k, i - 1); } }),
                e('button', { type: 'button', sinif: 'ok', metin: '↓', disabled: i === sira.length - 1, title: 'Aşağı taşı', 'aria-label': c.ad + ' süzgecini aşağı taşı',
                    onclick: function() { dlSiraTasi(k, i + 1); } }),
                e('button', { type: 'button', sinif: 'x', metin: '✕', title: c.ad + ' süzgecini kaldır', 'aria-label': c.ad + ' süzgecini kaldır',
                    onclick: function() { dlSuzgecKaldir(k); } })
            ]);
            sat.addEventListener('dragstart', function(ev) { surukle = k; sat.classList.add('tasiniyor'); try { ev.dataTransfer.setData('text/plain', k); ev.dataTransfer.effectAllowed = 'move'; } catch (x) {} });
            sat.addEventListener('dragend', function() { surukle = null; sat.classList.remove('tasiniyor'); });
            sat.addEventListener('dragover', function(ev) { if (surukle && surukle !== k) { ev.preventDefault(); sat.classList.add('hedef'); } });
            sat.addEventListener('dragleave', function() { sat.classList.remove('hedef'); });
            sat.addEventListener('drop', function(ev) { ev.preventDefault(); sat.classList.remove('hedef'); if (surukle && surukle !== k) dlSiraTasi(surukle, i); });
            liste.appendChild(sat);
        });
        if (!tarihler.length && !sira.length) liste.appendChild(e('div', { sinif: 'yok', metin: 'Süzgeç yok.' }));
        kutu.appendChild(liste);
        kutu.appendChild(e('div', { sinif: 'alt-cubuk' }, [
            e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', disabled: !(tarihler.length || sira.length), onclick: dlTumunuTemizle }),
            e('button', { sinif: 'i-d ana', type: 'button', metin: 'Tamam', stil: 'padding:5px 16px', onclick: dlKapat })
        ]));
        dlKonumla(kutu, dugme, kutu.querySelector('.sat button, .alt-cubuk .ana'), odakla);
    }
    // Bütün süzgeçleri kaldırır (durum ve sıralama kalır).
    function dlTumunuTemizle() {
        const L = D(), f = L.filtre;
        if (L === d.dl) d.dl.guncelleme = null;
        L.filtre = L.bos();
        Object.assign(L.filtre, { sirala: f.sirala, yon: f.yon });
        if (f.durum !== undefined) L.filtre.durum = f.durum;
        dlKapat();
        yukle();
    }
    function dlAcilirCiz(odakla) {
        dlAcilirKaldir();
        const id = D().acik;
        const dugme = id && kok && kok.querySelector('[data-dl="' + id + '"]');
        if (!dugme) { D().acik = null; return; }
        if (id === 'acilis_ya' || id === 'kapanis_ya') { dlYilAyCiz(id.replace('_ya', ''), dugme, odakla); return; }
        if (id === 'suzgecler') { dlSuzgeclerCiz(dugme, odakla); return; }
        const c = dlSutunBul(id);
        if (!c) { D().acik = null; return; }
        const f = D().filtre;
        const kutu = e('div', { sinif: 'i-dlp', role: 'dialog', 'aria-label': c.ad + ' süzgeci' });
        let giris = null, liste = null;
        // Yazıyla süzme: liste seçimi yoksa tablo da süzülür; seçim varsa yazı yalnız listeyi daraltır.
        const yaziUygula = function() {
            if (!giris) return false;
            const sec = dlSecim(c);
            if (sec.haric || sec.liste.length || giris.value.trim() === (f[c.k] || '')) return false;
            dlUygula(c.k, giris.value.trim());
            return true;
        };
        if (c.k && !c.kodlu) {
            giris = e('input', { type: 'text', autocomplete: 'off', spellcheck: 'false', value: D().yazi,
                placeholder: c.k === 'birim' ? 'Örn. ankara, istanbul 2' : 'Yazarak süzün…', 'aria-label': c.ad + ' için yazarak süz' });
            giris.addEventListener('input', function() {
                D().yazi = giris.value;
                if (liste) dlListeDoldur(c, liste);
                clearTimeout(dlAraZaman);
                dlAraZaman = setTimeout(yaziUygula, 350);
            });
            giris.addEventListener('keydown', function(ev) {
                if (ev.key === 'Escape') { ev.preventDefault(); dlKapat(); }
                else if (ev.key === 'Enter') { ev.preventDefault(); clearTimeout(dlAraZaman); if (!yaziUygula()) dlKapat(); }
            });
            kutu.appendChild(giris);
        }
        const sir = function(yon, ad) {
            return e('button', { sinif: 'i-d' + (f.sirala === c.s && f.yon === yon ? ' on' : ''), type: 'button', metin: ad,
                onclick: function() { f.sirala = c.s; f.yon = yon; f.sayfa = 1; yukle(); } });
        };
        kutu.appendChild(e('div', { sinif: 'sirala' }, c.tarih ? [sir('artan', 'Eskiden yeniye'), sir('azalan', 'Yeniden eskiye')]
                                                     : c.sayisal ? [sir('artan', 'Küçükten büyüğe'), sir('azalan', 'Büyükten küçüğe')]
                                                                 : [sir('artan', 'A → Z'), sir('azalan', 'Z → A')]));
        // Dosya No: yıla göre süzme (UYAP'taki gibi; birden çok yıl seçilebilir).
        const yilVar = c.k === 'dosya_no';
        if (yilVar) {
            const yillar = dlYillar(DL_YIL);
            kutu.appendChild(e('div', { sinif: 'bolum' }, [e('b', { metin: 'Dosya yılı' }),
                yillar.length ? dlIzgara(DL_YIL, yillar) : e('div', { sinif: 'yok', metin: 'Bu ölçütlerde dosya yok.' })]));
        }
        if (c.k) {
            // Sütunun açıklaması (varsa) seçeneklerin üstünde.
            if (c.not) kutu.appendChild(e('div', { sinif: 'yok', metin: c.not }));
            liste = e('div', { sinif: 'liste' }); kutu.appendChild(liste); dlListeDoldur(c, liste);
        } else {
            // Tarih sütunları: aralık ve yıl / ay seçimi üstteki süzgeç alanında. Sütunun kendi notu varsa (ör.
            // Kesinleştirme'de kesinleşme günü: yalnız sıralama) yalnız o yazılır.
            if (c.not) kutu.appendChild(e('div', { sinif: 'yok', metin: c.not }));
            else {
                const onEk = c.kapali ? 'kapanis' : 'acilis';
                kutu.appendChild(e('div', { sinif: 'yok', metin: c.kapali ? 'Kapanış tarihi aralığını ya da yılını / ayını yukarıdan seçin ("Kapalı" dosyalarda).'
                                                                         : 'Tarih aralığını yukarıdaki "Açılış tarihi" kutularından seçin.' }));
                kutu.appendChild(e('button', { sinif: 'i-d', type: 'button', metin: 'Yıl / ay seç…',
                    onclick: function() { D().acik = onEk + '_ya'; dlAcilirCiz(true); } }));
            }
        }
        const temizlenecek = !!(c.k && f[c.k]) || f.sirala === c.s || (yilVar && !!f.yil);
        kutu.appendChild(e('div', { sinif: 'alt-cubuk' }, [
            e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Temizle', disabled: !temizlenecek,
                onclick: function() {
                    if (c.k) f[c.k] = '';
                    if (yilVar) f.yil = '';
                    if (f.sirala === c.s) { f.sirala = ''; f.yon = 'artan'; }
                    D().yazi = '';
                    f.sayfa = 1;
                    yukle();
                } }),
            e('button', { sinif: 'i-d ana', type: 'button', metin: 'Tamam', stil: 'padding:5px 16px',
                onclick: function() { clearTimeout(dlAraZaman); yaziUygula(); dlKapat(); } })
        ]));
        dlKonumla(kutu, dugme, giris, odakla);
    }
    // Pencere dışına tıklayınca kapanır (açan düğmeye basmak da kapatır: düğmenin kendi işi).
    document.addEventListener('mousedown', function(ev) {
        if (!D().acik || !kok || !ev.target.closest) return;
        if (ev.target.closest('.i-dlp') || ev.target.closest('#cu-icra [data-dl]')) return;
        dlKapat();
    }, true);

    // UYAP'tan alma işleri. Önce tahmin gösterilir (kaç dosyaya, kaç istek, ne kadar sürer); kullanıcı "Başlat" deyince gider.
    // "liste": bütün açık dosyalar (süzgeç uygulanmaz). "takip" / "taraf": süzgeçteki dosyalardan yalnız eksiği olanlar.
    // "hepsi": ilk üçü birden (yeni ve kapanan dosyaların aranıp aranmayacağı sorulur). Tebligatlar ayrı iştir (tebPlanAc:
    // süzgeçteki dosyaların tebligatları; tebligatı hiç alınmamış dosyalara buradan ulaşılır). Kesinleşme burada alınmaz.
    // DL_TURLER: işin tam adı (kutu başlığı, okuyucu adı); DL_KISA: araç çubuğundaki "UYAP'tan al:" grubunda düğme yazısı.
    const DL_TURLER = {
        liste: 'Yeni ve kapanan dosyaları UYAP\'tan al', taraf: 'Eksik tarafları UYAP\'tan al',
        takip: 'Eksik takip türlerini UYAP\'tan al', hepsi: 'Yeni ve kapanan dosyaları, eksik taraf ve takip türlerini UYAP\'tan al'
    };
    const DL_KISA = { liste: 'Yeni ve kapanan dosyalar', taraf: 'Eksik taraflar', takip: 'Eksik takip türleri', hepsi: 'İlk üçü birden' };
    function sayi(n) { return Number(n || 0).toLocaleString('tr-TR'); }
    function sureYazisi(sn) {
        if (sn < 60) return '1 dakikadan az';
        const dk = Math.round(sn / 60);
        return dk < 60 ? '≈ ' + dk + ' dk' : '≈ ' + Math.floor(dk / 60) + ' sa ' + (dk % 60) + ' dk';
    }
    // "İlk üçü birden"de iki tahmin alınır: açık dosyalar listelenerek (hepsi) ve listelenmeden, yalnız eksikler (eksik);
    // kullanıcıya açık dosyaların en son ne zaman alındığı söylenip yeniden aranıp aranmayacağı sorulur
    // (kullanıcı isteği 21.11.2026: her seferinde baştan liste çekilmesin).
    async function dlGuncelle(mod) {
        if (gtSuruyor()) { d.gtAcik = true; gtCiz(); return; }
        d.tebPlan = null;
        try {
            const sorgu = 'dosyalar_istek?' + dlSorgusu(true) + '&mod=';
            // Seçim varsa tahmin yalnız seçili dosyalarla (1.12.2026).
            const gov = d.secim.size ? { secim: Array.from(d.secim) } : undefined;
            if (mod === 'hepsi') {
                const r = await Promise.all([istek(sorgu + 'hepsi', gov), istek(sorgu + 'eksik', gov)]);
                d.dl.onay = { mod: mod, ad: DL_TURLER[mod], t: r[0], eksik: r[1] };
            } else {
                d.dl.onay = { mod: mod, ad: DL_TURLER[mod], t: await istek(sorgu + mod, gov) };
            }
            d.dl.onay.avukat = await dlAvukatMetni(mod, gov);
        } catch (x) { bildir(x.message, 'hata'); return; }
        dlCiz();
    }
    // Plan kutusunda avukat dağılımı (çok avukatlı oturum, 14.12.2026): "12 dosya Av. A, 5 dosya Av. B ile". Bütün
    // liste her avukatın oturumuyla ayrı alınır. Tek avukatlı büroda boş (ek istek yok).
    async function avukatDagilimMetni(idler, gonderim) {
        if (!window.CU || !window.CU.avukat) return '';
        const v = await window.CU.avukat.liste();
        if (!v || !v.avukatlar || v.avukatlar.length < 2 || !idler || !idler.length) return '';
        try {
            const r = await istek('avukat_dagilimi', { dosyalar: idler, gonderim: !!gonderim });
            if (!r || !r.coklu || !r.metin) return '';
            const neden = (r.atlanan || []).map(function(x) { return x.neden + ' (' + x.sayi + ')'; }).join('; ');
            return 'Avukatlar: ' + r.metin + '.' + (neden ? ' İstek atılmayacaklar: ' + neden + '.' : '');
        } catch (x) { return ''; }
    }
    async function dlAvukatMetni(mod, gov) {
        if (!window.CU || !window.CU.avukat) return '';
        const v = await window.CU.avukat.liste();
        const l = (v && v.avukatlar) || [];
        if (l.length < 2) return '';
        if (mod === 'liste' || mod === 'hepsi') {
            return 'Her avukatın dosya listesi kendi oturumuyla ayrı alınır: ' + l.map(function(a) { return a.etiket || a.ad; }).join(', ') + '.';
        }
        const idler = await istek('dosyalar_kimlikleri?' + dlSorgusu(true) + '&mod=' + mod, gov).catch(function() { return []; });
        return avukatDagilimMetni(idler, false);
    }
    // "eksik": Tüm verileri güncelle, dosya listesi yeniden alınmadan (yalnız süzgeçteki açık dosyaların eksikleri;
    // sunucuda "hepsi" + seçili dosyalar, listedeki sırayla).
    async function dlBaslat(mod) {
        d.dl.onay = null;
        const istekGovdesi = { mod: mod === 'eksik' ? 'hepsi' : mod };
        try {
            if (mod !== 'liste') {
                const secili = d.secim.size > 0;
                const idler = await istek('dosyalar_kimlikleri?' + dlSorgusu(true) + '&mod=' + mod, secili ? { secim: Array.from(d.secim) } : undefined);
                if (mod === 'hepsi') istekGovdesi.hedefler = idler;
                else if (!idler.length) { bildir(kapsamSoz(true) + ' dosyalarda eksik yok; UYAP\'a istek gerekmiyor.'); dlCiz(); return; }
                else { istekGovdesi.dosyalar = idler; istekGovdesi.suzgecten = !secili; }
            }
            d.gt = await gtIstek('', istekGovdesi);
            d.gtAcik = true;
            gtYokla();
        } catch (x) { bildir(x.message, 'hata'); }
        if (d.sekme === 'dosyalar') dlCiz();
    }
    // ── Dosya ara ve ekle (05.12.2026, kullanıcı isteği: "açılış tarihine, icra dairesine göre dosya listelemesi yapıp
    // çıkanları büroya eklemek istiyorum; tek seferde tüm listeyi alması çok uzun sürüyor"). Listeleme UYAP'ta
    // `mod: "ara"` toplu işiyle yapılır (500 dosyada 1 istek) ve hiçbir şey kaydedilmez; seçilen dosyalar sırayla
    // "Büroya ekle" tek dosya işiyle eklenir (buroya_ekle.js seçenekleri; son seçim ortak). Hariç tutma kuralı
    // (icra dairesi adı, MTS; `icra_haric`) listede işaretlenir, bu dosyalar kendiliğinden seçilmez.
    // İcra daireleri: giriş yapmış kullanıcının UYAP hesabından (portalın Dosya Sorgulama ekranındaki liste:
    // avukat_mahkemeleri_sorgula, avukatın dosyası olan bütün daireler; 05.12.2026 kullanıcı isteği: "başka kullanıcılar
    // da dosyalarının olduğu daireleri çekebilsin"). Her kullanıcı kendi listesini alır; sayfa açık kaldıkça bellekte durur.
    let araDaireBellek = null;
    async function araUyapDaireleri(yenile) {
        if (araDaireBellek && !yenile) return araDaireBellek;
        const r = await window.fetch('/avukat_mahkemeleri_sorgula.ajx', { method: 'POST', cache: 'no-store', credentials: 'include',
            headers: { 'Content-Type': 'application/json', 'Accept': 'application/json, text/plain, */*' },
            body: JSON.stringify({ yargiTuru: '2', yargiBirimi: '1101', dosyaKapaliMi: false }) });
        const j = await r.json().catch(function() { return null; });
        const l = (Array.isArray(j) ? j : []).filter(function(m) { return m && m.birimId && m.birimAdi; })
            .map(function(m) { return { birim_id: String(m.birimId), ad: String(m.birimAdi) }; });
        if (!l.length) throw new Error('UYAP icra dairesi listesini vermedi' + (j && j.message ? ': ' + j.message : ' (oturum kapanmış olabilir)') + '.');
        l.sort(function(x, y) { return x.ad.localeCompare(y.ad, 'tr'); });
        araDaireBellek = l;
        return l;
    }
    async function araDaireleriAl(a, yenile) {
        a.daireYukleniyor = true; a.daireHata = ''; araCiz();
        try { a.birimler = await araUyapDaireleri(yenile); a.daireKaynak = 'uyap'; }
        catch (x) { a.daireHata = x.message; if (!a.birimler || a.daireKaynak !== 'uyap') { a.birimler = a.buroBirimleri || []; a.daireKaynak = 'buro'; } }
        a.daireYukleniyor = false;
        if (d.dl.ara === a) araCiz();
    }
    // Daire seçimi (05.12.2026, kullanıcı isteği: "tümünü seç diyip istemediğim daireleri çıkartırsam birimime ait
    // olmayan dosyaları hiç çekmemiş olurum"): çıkarılan daireler büro ayarıdır (`dosya_haric`, tam adlarıyla): aramada
    // listelenmez, "Yeni ve kapanan dosyalar" taramasında da büroya yazılmaz. Listeye yeni gelen daire seçili başlar.
    function araDaireAnahtari(ad) { return trKucuk(ad || '').trim(); }
    function araCikanMi(a, b) { return a.cikan.has(araDaireAnahtari(b.ad)); }
    function araSeciliDaireler(a) { return (a.birimler || []).filter(function(b) { return !araCikanMi(a, b); }); }
    let araKuralSirasi = Promise.resolve();
    function araCikanYaz(a) {
        const govdesi = { daireler: Array.from(a.cikan.values()), mts: !!a.mts };
        araKuralSirasi = araKuralSirasi.then(function() { return istek('dosya_haric', govdesi); })
            .then(function(k) { a.kural = k; }, function(x) { bildir('Daire seçimi kaydedilemedi: ' + x.message, 'hata'); });
    }
    function araDairePaneli(a, kapali) {
        const l = a.birimler || [], yazi = trKucuk(a.daireYazi || '');
        const gorunen = l.filter(function(b) { return !yazi || trKucuk(b.ad).indexOf(yazi) >= 0; });
        const degis = function(liste, sec) { liste.forEach(function(b) { const k = araDaireAnahtari(b.ad); if (sec) a.cikan.delete(k); else a.cikan.set(k, b.ad); }); araCikanYaz(a); araCiz(); };
        const ara = e('input', { type: 'search', value: a.daireYazi || '', placeholder: 'Daire ara', 'aria-label': 'İcra dairesi ara', stil: 'width:220px', disabled: kapali });
        ara.addEventListener('input', function() {
            a.daireYazi = ara.value; const yer = ara.selectionStart; araCiz();
            const yeni = govde.querySelector('.i-ara input[type=search]'); if (yeni) { yeni.focus(); try { yeni.setSelectionRange(yer, yer); } catch (x) {} }
        });
        const kd = function(metin, title, fn) { return e('button', { sinif: 'i-d kucuk', type: 'button', metin: metin, title: title, disabled: kapali, onclick: fn }); };
        // Daire grupları (05.12.2026, kullanıcı: "banka ve aboneliği kaldırmama rağmen abonelik … çıkıyor"): "+/−" düğmesi
        // durumu göstermiyordu; onay kutusu: dolu = hepsi aranır, yarım = bir kısmı, boş = hiçbiri. Yanında seçili/toplam.
        const kutuEtiket = function(k, metin, title) { return e('label', { sinif: 'i-d kucuk', title: title || '', stil: 'display:inline-flex;gap:4px;align-items:center;cursor:pointer' }, [k, e('span', { metin: metin })]); };
        const gruplar = DL_GRUPLAR.map(function(g) {
            const uyan = l.filter(function(b) { return g[1](trKucuk(b.ad)); });
            if (!uyan.length) return null;
            const dahil = uyan.filter(function(b) { return !araCikanMi(a, b); }).length;
            const k = e('input', { type: 'checkbox', disabled: kapali });
            k.checked = dahil === uyan.length; k.indeterminate = dahil > 0 && dahil < uyan.length;
            k.addEventListener('change', function() { degis(uyan, k.checked); });
            return kutuEtiket(k, g[0] + ' daireleri (' + dahil + ' / ' + uyan.length + ')', 'Adında bu ifade geçen daireleri birlikte arar ya da çıkarır: ' + uyan.map(function(b) { return b.ad; }).join(', '));
        });
        // MTS UYAP'ta bir icra dairesi değil, dosya türüdür: daire listesinde yer almaz; burada ayrı seçilir (büro ayarı).
        const mtsK = e('input', { type: 'checkbox', disabled: kapali });
        mtsK.checked = !a.mts;
        mtsK.addEventListener('change', function() { a.mts = !mtsK.checked; araCikanYaz(a); araCiz(); });
        const mtsSec = kutuEtiket(mtsK, 'Merkezi Takip Sistemi (MTS) dosyaları', 'MTS UYAP\'ta ayrı bir icra dairesi değil, dosya türüdür; o yüzden daire listesinde yoktur. Boşsa MTS dosyaları listede seçilmez ve "Yeni ve kapanan dosyalar" taramasında büroya yazılmaz.');
        const varAd = new Set(l.map(function(b) { return araDaireAnahtari(b.ad); }));
        const listedeYok = Array.from(a.cikan.entries()).filter(function(x) { return !varAd.has(x[0]); });
        const satirlar = gorunen.map(function(b) {
            const k = e('input', { type: 'checkbox', disabled: kapali });
            k.checked = !araCikanMi(a, b);
            k.addEventListener('change', function() { degis([b], k.checked); });
            return e('label', { stil: 'display:flex;gap:6px;align-items:center;padding:2px 4px' }, [k, e('span', { metin: b.ad })]);
        });
        return e('div', { stil: 'border:1px solid var(--i-cizgi,#ddd);border-radius:6px;padding:8px;margin:4px 0 8px' }, [
            e('div', { stil: 'display:flex;gap:6px;flex-wrap:wrap;align-items:center;margin-bottom:6px' }, [ara,
                kd(yazi ? 'Görünenleri seç' : 'Tümünü seç', '', function() { degis(gorunen, true); }),
                kd(yazi ? 'Görünenleri çıkar' : 'Hiçbiri', '', function() { degis(gorunen, false); })].concat(gruplar, [mtsSec])),
            e('div', { stil: 'max-height:240px;overflow:auto;columns:2 280px;column-gap:16px' }, satirlar.length ? satirlar : [e('div', { sinif: 'silik', metin: 'Bu aramaya uyan daire yok.' })]),
            listedeYok.length ? e('div', { sinif: 'i-gt-not', stil: 'margin-top:6px' }, [e('span', { metin: 'Çıkarılmış ama UYAP listenizde olmayan adlar (aramayı etkilemez; geri almak için işaretleyin): ' })].concat(listedeYok.map(function(x) {
                const k = e('input', { type: 'checkbox', disabled: kapali });
                k.addEventListener('change', function() { a.cikan.delete(x[0]); araCikanYaz(a); araCiz(); });
                return e('label', { stil: 'display:inline-flex;gap:4px;align-items:center;margin-right:10px' }, [k, e('span', { metin: x[1] })]);
            }))) : null]);
    }
    function araTarihIso(gunOnce) { const t = new Date(Date.now() - gunOnce * 86400000); return t.getFullYear() + '-' + String(t.getMonth() + 1).padStart(2, '0') + '-' + String(t.getDate()).padStart(2, '0'); }
    async function araAc() {
        if (d.dl.ara) { d.dl.ara = null; dlCiz(); return; }
        d.dl.onay = null; d.tebPlan = null;
        const a = d.dl.ara = { cikan: new Map(), suz: {}, suzAcik: null, daireAcik: false, daireYazi: '', bas: araTarihIso(30), son: araTarihIso(0), birimler: null, kural: null,
            isId: null, sonuc: null, hata: '', secim: new Set(), kuyruk: null, kuyrukOge: null, kuyrukGonderiliyor: null, secenekAcik: false,
            buroBirimleri: [], daireKaynak: '', daireHata: '', daireYukleniyor: false,
            taraf: { kurum: false, adi: '', soyadi: '', tckn: '', kurum_adi: '', vergi_no: '', mersis_no: '' } };
        dlCiz();
        const daireler = araDaireleriAl(a, false);
        kuyrukTamSon = 0; kuyrukYokla();
        try {
            const r = await Promise.all([d.ozet ? Promise.resolve(d.ozet) : istek('ozet'), istek('dosya_haric')]);
            if (d.dl.ara !== a) return;
            a.buroBirimleri = (r[0] && r[0].birimler) || [];
            if (a.daireKaynak === 'buro' || (!a.birimler && !a.daireYukleniyor)) a.birimler = a.buroBirimleri;
            a.kural = r[1];
            a.mts = !!(a.kural && a.kural.mts);
            a.cikan = new Map(((a.kural && a.kural.daireler) || []).map(function(n) { return [araDaireAnahtari(n), n]; }));
        } catch (x) { a.hata = x.message; }
        await daireler;
        araCiz();
    }
    function araCiz() {
        const eski = govde && govde.querySelector('.i-ara');
        if (!d.dl || !d.dl.ara) { if (eski) eski.remove(); return; }
        const kay = eski && eski.querySelector('[data-ara-tablo]'), yer = kay ? kay.scrollTop : 0;
        const yeni = araKutusu();
        if (eski) eski.replaceWith(yeni); else dlCiz();
        const yk = yer && yeni.querySelector('[data-ara-tablo]'); if (yk) yk.scrollTop = yer;
    }
    // Toplu iş bitince (gtYokla) sonuç alınır.
    function araSonucuAl(t) {
        const a = d.dl && d.dl.ara;
        if (!a || !t || t.mod !== 'ara' || t.id !== a.isId || GT_SON.indexOf(t.durum) < 0 || a.sonuc) return;
        a.sonuc = Array.isArray(t.ara_sonuc) ? t.ara_sonuc : [];
        if (t.durum !== 'bitti' && !a.sonuc.length) a.hata = t.mesaj || 'Listeleme tamamlanamadı.';
        a.secim = new Set();
        a.sonuc.forEach(function(x, i) { if (x.buro == null && !x.haric) a.secim.add(i); });
    }
    async function araListele() {
        const a = d.dl.ara;
        if (gtSuruyor()) { bildir(SUREN_IS_IPUCU); return; }
        const tf = a.taraf, tarafVar = tf.kurum ? !!(tf.kurum_adi.trim() || tf.vergi_no.trim() || tf.mersis_no.trim()) : !!(tf.adi.trim() || tf.soyadi.trim() || tf.tckn.trim());
        const secili = araSeciliDaireler(a), tumu = secili.length === (a.birimler || []).length;
        if (!secili.length) { bildir('En az bir icra dairesi seçin.', 'hata'); return; }
        if (tumu && !a.bas && !a.son && !tarafVar) { bildir('Bütün daireler seçiliyken açılış tarihi ya da taraf bilgisi girin (ya da daire çıkarın).', 'hata'); return; }
        const b = secili.length === 1 ? secili[0] : null;
        a.sonuc = null; a.hata = ''; a.secim = new Set(); a.secenekAcik = false;
        try {
            const t = await gtIstek('', { mod: 'ara', birim_id: b ? b.birim_id : '', birim_adi: b ? b.ad : '', acilis_bas: a.bas, acilis_son: a.son, taraf: tarafVar ? tf : null,
                birimler: !tumu && !b ? secili.map(function(x) { return x.birim_id; }) : null });
            if (!t || t.mod !== 'ara') { a.hata = 'Süren başka bir toplu işlem var; bitince yeniden listeleyin.'; d.gt = t; d.gtAcik = true; gtYokla(); araCiz(); return; }
            a.isId = t.id;
            d.gt = t; d.gtAcik = true;
            gtYokla();
        } catch (x) { a.hata = x.message; }
        araCiz();
    }
    // Büroya ekleme sunucuda sırayla yürür (06.12.2026, kullanıcı: "telefonumu ve ekranı açık tutmam gerekiyor"):
    // seçilenler ofis bilgisayarındaki kuyruğa verilir; sayfa, telefon ya da tarayıcı kapansa da sürer. Sayfa yalnız
    // izler (açılınca kaldığı yerden gösterir). Liste 500'erli parçalarla gönderilir (telefon bağlantısında büyük istek takılmasın).
    async function kuyrukIstek(yol, govde) {
        let r;
        try {
            r = await cuFetch(GT_UC + '/kuyruk' + yol, govde === undefined ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
        const j = await cuJson(r);
        if (j.error) throw new Error(j.error);
        return j.kuyruk || null;
    }
    function araAnahtar(x) { return String(x.birimId == null ? '' : x.birimId).trim() + '|' + String(x.dosyaNo || '').trim(); }
    // Kartın yalnız künye alanları gider (sunucu da yalnız bunları kabul eder).
    const ARA_KART_ALANLARI = ['birimId', 'birimAdi', 'dosyaNo', 'dosyaId', 'dosyaTurKod', 'dosyaTurKodAciklama', 'dosyaTur', 'dosyaDurumKod', 'dosyaDurum', 'birimTuru1', 'birimTuru2', 'birimTuru3'];
    function araKart(x) { const k = {}; ARA_KART_ALANLARI.forEach(function(a) { if (x[a] != null) k[a] = x[a]; }); return k; }
    let kuyrukZaman = null, kuyrukTamSon = 0;
    async function kuyrukYokla() {
        clearTimeout(kuyrukZaman);
        const a = d.dl && d.dl.ara;
        if (!a) return;
        let ciz = true;
        try {
            const tam = Date.now() - kuyrukTamSon > 10000 || (a.kuyruk && a.kuyruk.calisiyor);
            const k = await kuyrukIstek(tam && a.sonuc && (!a.kuyruk || Date.now() - kuyrukTamSon > 10000 || !a.kuyrukOge) ? '?tam=1' : '');
            if (!d.dl || d.dl.ara !== a) return;
            const onceki = a.kuyruk;
            a.kuyruk = k;
            if (k && k.ogeler) { kuyrukTamSon = Date.now(); a.kuyrukOge = new Map(k.ogeler.map(function(o) { return [o.anahtar, o]; })); }
            if (k && k.suren && a.kuyrukOge) a.kuyrukOge.set(k.suren.anahtar, k.suren);
            if (onceki && onceki.calisiyor && k && !k.calisiyor) { kuyrukTamSon = 0; yukle(); }
            // Güvenlik doğrulaması açıkken kutu yeniden çizilmez (doğrulama penceresi kaybolmasın).
            if (k && k.captcha && a.kuyrukCaptcha === k.captcha.n && govde && govde.querySelector('.i-ara [data-captcha]')) ciz = false;
            a.kuyrukCaptcha = k && k.captcha ? k.captcha.n : null;
            if (k && k.calisiyor) kuyrukZaman = setTimeout(kuyrukYokla, 2500);
            else if (onceki && onceki.calisiyor && k) kuyrukZaman = setTimeout(kuyrukYokla, 500);
        } catch (x) { if (a.kuyruk && a.kuyruk.calisiyor) kuyrukZaman = setTimeout(kuyrukYokla, 10000); }
        if (ciz) araCiz();
    }
    async function araEkle(sec, liste) {
        const a = d.dl.ara;
        const sira = Array.from(liste || []).sort(function(x, y) { return x - y; }).filter(function(i) { return a.sonuc[i] && a.sonuc[i].buro == null; });
        if (!sira.length) { bildir('Eklenecek dosya seçilmedi.', 'hata'); return; }
        const govdesi = window.__cuBuroyaEkle.istekGovdesi({}, sec);
        delete govdesi.kart; delete govdesi.ekle;
        a.secenekAcik = false; a.kuyrukGonderiliyor = { n: 0, top: sira.length };
        araCiz();
        try {
            const PARCA = 500;
            let k = null;
            for (let n = 0; n < sira.length; n += PARCA) {
                const kartlar = sira.slice(n, n + PARCA).map(function(i) { return araKart(a.sonuc[i]); });
                k = n === 0 ? await kuyrukIstek('', { secenek: govdesi, kartlar: kartlar }) : await kuyrukIstek('/ekle', { id: k.id, secenek: govdesi, kartlar: kartlar });
                a.kuyrukGonderiliyor.n = Math.min(sira.length, n + PARCA);
                if (d.dl.ara === a) { a.kuyruk = k; araCiz(); }
            }
            a.kuyrukOge = new Map();
            sira.forEach(function(i) { a.kuyrukOge.set(araAnahtar(a.sonuc[i]), { durum: 'sirada' }); a.secim.delete(i); });
            kuyrukTamSon = Date.now();
        } catch (x) { bildir('Büroya ekleme başlatılamadı: ' + x.message, 'hata'); }
        a.kuyrukGonderiliyor = null;
        araCiz();
        kuyrukYokla();
    }
    // Kuyruğun durumu (sonuç listesi olmasa da: sayfa sonradan açıldıysa).
    function araKuyrukKutusu(a) {
        const kq = a.kuyruk, gon = a.kuyrukGonderiliyor;
        if (gon) return e('div', { sinif: 'i-gt-not', role: 'status', stil: 'color:var(--i-yazi);margin-top:6px', metin: 'Ofis bilgisayarına gönderiliyor: ' + sayi(gon.n) + ' / ' + sayi(gon.top) + ' dosya…' });
        if (!kq || !kq.toplam) return null;
        const kap = e('div', { stil: 'border:1px solid var(--i-cizgi,#ddd);border-radius:6px;padding:8px;margin:8px 0' });
        const islenen = kq.eklendi + kq.hata;
        kap.appendChild(e('div', { stil: 'font-weight:600', role: 'status', metin: (kq.calisiyor ? 'Büroya ekleniyor: ' : 'Büroya ekleme: ') + sayi(islenen) + ' / ' + sayi(kq.toplam) + ' dosya ('
            + sayi(kq.eklendi) + ' eklendi' + (kq.hata ? ', ' + sayi(kq.hata) + ' eklenemedi' : '') + (kq.sirada ? ', ' + sayi(kq.sirada) + ' sırada' : '') + ')' }));
        if (kq.calisiyor) kap.appendChild(e('div', { sinif: 'i-gt-not', metin: 'Ofis bilgisayarında sürüyor: sayfayı, tarayıcıyı ya da telefonu kapatabilirsiniz. Yeniden açınca buradan izlersiniz.'
            + (kq.suren && kq.suren.mesaj ? ' Şu an: ' + kq.suren.mesaj : '') }));
        if (kq.duraklama) kap.appendChild(e('div', { sinif: 'i-gt-uyari', metin: kq.duraklama }));
        if (kq.captcha && kq.is_id && typeof gtCaptchaCiz === 'function') { const ck = e('div', { sinif: 'i-gt-not' }); kap.appendChild(ck); gtCaptchaCiz(ck, { id: kq.is_id, captcha: kq.captcha }, '/dosya', kuyrukYokla); }
        const dd = function(metin, title, fn, dis) { return e('button', { sinif: 'i-d kucuk', type: 'button', metin: metin, title: title || '', disabled: !!dis, onclick: fn }); };
        const eylem = async function(yol) { try { a.kuyruk = await kuyrukIstek(yol, {}); } catch (x) { bildir(x.message, 'hata'); } kuyrukYokla(); };
        kap.appendChild(e('div', { sinif: 'i-eylem', stil: 'justify-content:flex-start;gap:6px' }, [
            kq.calisiyor && !kq.dur ? dd('Durdur', 'Süren dosya bitince durur; kalanlar sırada bekler', function() { eylem('/durdur'); }) : null,
            kq.dur && kq.sirada ? dd('Devam et (' + sayi(kq.sirada) + ' dosya)', 'Sırada kalanları eklemeyi sürdürür', function() { eylem('/devam'); }) : null]));
        return kap;
    }
    function araKutusu() {
        const a = d.dl.ara;
        const kutu = e('div', { sinif: 'i-gt i-ara', role: 'region', 'aria-label': 'Dosya ara ve ekle' });
        const ekleniyor = !!(a.kuyrukGonderiliyor || (a.kuyruk && a.kuyruk.calisiyor));
        const listeleniyor = !!(a.isId && !a.sonuc);
        kutu.appendChild(e('div', { sinif: 'i-gt-ust' }, [e('b', { metin: 'Dosya ara ve ekle' }), e('div', { sinif: 'i-bosluk' }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kapat', disabled: !!a.kuyrukGonderiliyor, title: ekleniyor ? 'Ekleme ofis bilgisayarında sürer' : '', onclick: function() { clearTimeout(kuyrukZaman); d.dl.ara = null; dlCiz(); } })]));
        kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'UYAP\'taki açık icra dosyalarınız icra dairesine, açılış tarihine ya da tarafa göre listelenir (UYAP\'ın Dosya Sorgulama → Detaylı arama ekranı gibi; 500 dosyada 1 istek). Hiçbir şey kaydedilmez; yalnız seçtikleriniz büroya eklenir.' }));
        if (a.hata) kutu.appendChild(e('div', { sinif: 'dp-nf-hata', role: 'alert', metin: a.hata }));
        // Kapsam
        const dsec = araSeciliDaireler(a), dtop = (a.birimler || []).length;
        const daire = e('button', { sinif: 'i-d' + (dsec.length < dtop ? ' dolu' : ''), type: 'button', 'aria-expanded': a.daireAcik ? 'true' : 'false',
            disabled: !dtop, title: 'Aranacak icra dairelerini seçin: tümünü seçip istemediklerinizi çıkarabilirsiniz (bu bilgisayarda hatırlanır)',
            onclick: function() { a.daireAcik = !a.daireAcik; araCiz(); } },
            [huni(), e('span', { metin: !dtop ? 'İcra daireleri…' : dsec.length === dtop ? 'Bütün icra daireleri (' + dtop + ')' : dsec.length === 1 ? dsec[0].ad : dsec.length + ' / ' + dtop + ' icra dairesi' })]);
        const tarih = function(k, ad) {
            return e('input', { type: 'date', value: a[k], title: ad, 'aria-label': ad, disabled: listeleniyor || ekleniyor,
                onchange: function(ev) { if (tarihTamMi(ev.target.value)) a[k] = ev.target.value; } });
        };
        kutu.appendChild(e('div', { sinif: 'i-eylem', stil: 'flex-wrap:wrap;align-items:center;gap:8px;justify-content:flex-start' }, [
            daire, e('span', { metin: 'Açılış:' }), tarih('bas', 'Açılış tarihi: başlangıç'), '–', tarih('son', 'Açılış tarihi: bitiş'),
            e('button', { sinif: 'i-d ana', type: 'button', metin: listeleniyor ? 'Listeleniyor…' : 'Listele', disabled: listeleniyor || ekleniyor || gtSuruyor(),
                title: gtSuruyor() && !listeleniyor ? SUREN_IS_IPUCU : 'UYAP\'ta listeler; kaydetmez', onclick: araListele })]));
        if (a.daireAcik && dtop) kutu.appendChild(araDairePaneli(a, listeleniyor || ekleniyor));
        // Taraf
        const tf = a.taraf, kapali = listeleniyor || ekleniyor;
        const alan = function(k, ad, ek) {
            return e('input', Object.assign({ type: 'text', value: tf[k], placeholder: ad, 'aria-label': ad, title: ad, disabled: kapali, stil: 'width:150px',
                oninput: function(ev) { tf[k] = ev.target.value; } }, ek || {}));
        };
        const turSec = e('select', { 'aria-label': 'Taraf türü', disabled: kapali, onchange: function(ev) { tf.kurum = ev.target.value === 'kurum'; araCiz(); } }, [
            e('option', { value: 'kisi', metin: 'Gerçek kişi', selected: !tf.kurum }), e('option', { value: 'kurum', metin: 'Kurum / şirket', selected: tf.kurum })]);
        kutu.appendChild(e('div', { sinif: 'i-eylem', stil: 'flex-wrap:wrap;align-items:center;gap:8px;justify-content:flex-start' }, [e('span', { metin: 'Taraf (isteğe bağlı):' }), turSec].concat(tf.kurum
            ? [alan('kurum_adi', 'Kurum adı', { stil: 'width:220px' }), alan('vergi_no', 'Vergi no (10 hane)', { inputmode: 'numeric', maxlength: 10 }), alan('mersis_no', 'MERSİS no (16 hane)', { inputmode: 'numeric', maxlength: 16 })]
            : [alan('adi', 'Ad'), alan('soyadi', 'Soyad'), alan('tckn', 'TC kimlik no (11 hane)', { inputmode: 'numeric', maxlength: 11 })])));
        const kaynak = a.daireYukleniyor ? 'İcra daireleri UYAP hesabınızdan alınıyor…'
            : a.daireKaynak === 'uyap' ? 'İcra dairesi listesi UYAP hesabınızdan: dosyanızın olduğu ' + sayi((a.birimler || []).length) + ' daire (büroda olmasa da).'
            : 'İcra dairesi listesi UYAP\'tan alınamadı' + (a.daireHata ? ' (' + a.daireHata + ')' : '') + '; şimdilik yalnız büroda dosyası olan daireler gösteriliyor.';
        kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'display:flex;gap:8px;align-items:center;flex-wrap:wrap' }, [e('span', { metin: kaynak + ' Daire, tarih ve tarafı birlikte de kullanabilirsiniz. Seçmediğiniz dairelerin dosyaları listeye gelmez ve hiçbiri kaydedilmez; yalnız seçip eklediğiniz dosyalar büroya girer. Bütün daireler seçiliyken tarih ya da taraf girin.' }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Daireleri yenile', disabled: a.daireYukleniyor || kapali, title: 'UYAP\'tan yeniden al (1 istek)', onclick: function() { araDaireleriAl(a, true); } })]));
        if (dtop > dsec.length || a.mts) kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: (dtop > dsec.length ? 'Çıkardığınız ' + sayi(dtop - dsec.length) + ' icra dairesi' : 'MTS dosyaları') + (dtop > dsec.length && a.mts ? ' ve MTS dosyaları' : '') + ' büroya alınmaz: aramada listelenmez, "Yeni ve kapanan dosyalar" taramasında da yazılmaz (büroda zaten kayıtlı dosyalara dokunulmaz). Değiştirmek için icra daireleri düğmesine basın.' }));
        const kqKutu = araKuyrukKutusu(a);
        if (kqKutu) kutu.appendChild(kqKutu);
        if (listeleniyor) { kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'UYAP\'ta listeleniyor; ilerleme aşağıdaki toplu işlem kutusunda.' })); return kutu; }
        if (!a.sonuc) return kutu;
        // Sonuç tablosu
        const l = a.sonuc;
        // Eklenen dosyalar büroda sayılır (Aç düğmesi, durum süzgeci).
        if (a.kuyrukOge) l.forEach(function(x) { if (x.buro == null) { const o = a.kuyrukOge.get(araAnahtar(x)); if (o && o.durum === 'eklendi' && o.dosya) x.buro = o.dosya; } });
        const yeniler = l.filter(function(x) { return x.buro == null; }).length, haric = l.filter(function(x) { return x.haric; }).length;
        kutu.appendChild(e('div', { stil: 'font-weight:600;margin:8px 0 4px', metin: sayi(l.length) + ' dosya bulundu: ' + sayi(l.length - yeniler) + ' büroda kayıtlı, ' + sayi(yeniler) + ' yeni'
            + (haric ? ' (' + sayi(haric) + ' tanesi hariç tutma kuralına uyuyor)' : '') + '.' }));
        if (!l.length) return kutu;
        // Süzgeç (05.12.2026, kullanıcı isteği: "gelen dosyaları da tıpkı sekmelerdeki gibi süzgeçle süzme, süzülenleri
        // toplu olarak seçme ve seçimi kaldırma olsun"): başlığa basınca değerler onay kutularıyla (adetleriyle) açılır.
        const SUT = [
            { k: 'birim', ad: 'İcra dairesi', v: function(x) { return x.birimAdi || ''; } },
            { k: 'no', ad: 'Dosya no', yazi: true, v: function(x) { return x.dosyaNo || ''; } },
            { k: 'tur', ad: 'Tür', v: function(x) { return x.dosyaTur || ''; } },
            { k: 'yil', ad: 'Açılış', suzAd: 'Açılış yılı', v: function(x) { const m = /(\d{4})/.exec(x.acilis || ''); return m ? m[1] : ''; } },
            { k: 'durum', ad: 'Durum', v: function(x) { return x.buro != null ? 'Büroda kayıtlı' : x.haric ? 'Hariç tutulan' : 'Yeni'; } }
        ];
        const etkin = function(c) { const v = a.suz[c.k]; return c.yazi ? !!(v && v.trim()) : !!(v && v.size); };
        const uyar = function(x, haric) {
            return SUT.every(function(c) {
                if (c === haric || !etkin(c)) return true;
                return c.yazi ? trKucuk(c.v(x)).indexOf(trKucuk(a.suz[c.k].trim())) >= 0 : !a.suz[c.k].has(c.v(x));
            });
        };
        const gorunen = l.map(function(x, i) { return i; }).filter(function(i) { return uyar(l[i]); });
        const suzImza = SUT.map(function(c) { const v = a.suz[c.k]; return c.yazi ? (v || '') : Array.from(v || []).sort().join('|'); }).join('¦');
        if (a.suzImza !== suzImza) { a.suzImza = suzImza; a.sayfa = 0; }
        const secilebilir = gorunen.filter(function(i) { return l[i].buro == null; });
        const suzgecVar = SUT.some(etkin);
        const kilit = !!ekleniyor;
        const toplu = function(liste, sec) { liste.forEach(function(i) { if (sec) a.secim.add(i); else a.secim.delete(i); }); araCiz(); };
        const kd = function(metin, title, fn, dis) { return e('button', { sinif: 'i-d kucuk', type: 'button', metin: metin, title: title || '', disabled: kilit || !!dis, onclick: fn }); };
        const seciliToplam = Array.from(a.secim).filter(function(i) { return l[i] && l[i].buro == null; }).length;
        const seciliGorunen = secilebilir.filter(function(i) { return a.secim.has(i); }).length;
        kutu.appendChild(e('div', { stil: 'display:flex;gap:6px;flex-wrap:wrap;align-items:center;margin:4px 0' }, [
            e('span', { metin: (suzgecVar ? 'Süzgeçte ' + sayi(gorunen.length) + ' dosya (' + sayi(secilebilir.length) + ' yeni)' : sayi(l.length) + ' dosya') + ' · seçili ' + sayi(seciliToplam)
                + (seciliToplam > seciliGorunen ? ' (' + sayi(seciliToplam - seciliGorunen) + ' tanesi süzgeç dışında)' : '') }),
            kd((suzgecVar ? 'Süzülenlerin' : 'Yenilerin') + ' tümünü seç', 'Büroda olmayanları seçer', function() { toplu(secilebilir, true); }, !secilebilir.length),
            kd((suzgecVar ? 'Süzülenlerin' : 'Bütün') + ' seçimini kaldır', '', function() { toplu(secilebilir, false); }, !seciliGorunen),
            suzgecVar && seciliToplam > seciliGorunen ? kd('Bütün seçimi kaldır', 'Süzgeç dışındakiler de', function() { a.secim = new Set(); araCiz(); }) : null,
            suzgecVar ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', disabled: kilit, onclick: function() { a.suz = {}; a.suzAcik = null; araCiz(); } }) : null]));
        // Açık süzgeç penceresi (tablonun üstünde)
        const ac = SUT.find(function(c) { return c.k === a.suzAcik; });
        if (ac) {
            const govdesi = [];
            if (ac.yazi) {
                const g = e('input', { type: 'search', value: a.suz[ac.k] || '', placeholder: 'İçinde geçen (ör. 2026/)', 'aria-label': ac.ad + ' süzgeci', 'data-ara-suz': '1', stil: 'width:220px' });
                g.addEventListener('input', function() {
                    a.suz[ac.k] = g.value; const yer = g.selectionStart; araCiz();
                    const y = govde.querySelector('.i-ara [data-ara-suz]'); if (y) { y.focus(); try { y.setSelectionRange(yer, yer); } catch (x) {} }
                });
                govdesi.push(g);
            } else {
                const adet = new Map();
                l.forEach(function(x) { if (uyar(x, ac)) { const v = ac.v(x); adet.set(v, (adet.get(v) || 0) + 1); } });
                (a.suz[ac.k] || new Set()).forEach(function(v) { if (!adet.has(v)) adet.set(v, 0); });
                const degerler = Array.from(adet.keys()).sort(function(x, y) { return ac.k === 'yil' ? y.localeCompare(x) : trSirala.compare(x, y); });
                const set = function(v, sec) { const h = a.suz[ac.k] = a.suz[ac.k] || new Set(); if (sec) h.delete(v); else h.add(v); };
                const kapatilan = ac.k === 'birim' ? Array.from(a.suz.birim || []).filter(function(v) { return v && !a.cikan.has(araDaireAnahtari(v)); }) : [];
                govdesi.push(e('div', { stil: 'display:flex;gap:6px;margin-bottom:6px;flex-wrap:wrap' }, [
                    kd('Tümünü seç', '', function() { a.suz[ac.k] = new Set(); araCiz(); }),
                    kd('Hiçbiri', '', function() { a.suz[ac.k] = new Set(degerler); araCiz(); }),
                    kapatilan.length ? kd('İşaretini kaldırdığım ' + kapatilan.length + ' daireyi aramalardan da çıkar', 'Büro ayarına yazılır: sonraki aramalarda listelenmez, "Yeni ve kapanan dosyalar" taramasında da büroya alınmaz', function() {
                        kapatilan.forEach(function(v) { a.cikan.set(araDaireAnahtari(v), v); });
                        araCikanYaz(a); bildir(kapatilan.length + ' icra dairesi aramalardan çıkarıldı.'); araCiz();
                    }) : null]));
                govdesi.push(e('div', { stil: 'max-height:220px;overflow:auto;columns:2 260px;column-gap:16px' }, degerler.map(function(v) {
                    const k = e('input', { type: 'checkbox', disabled: kapali });
                    k.checked = !(a.suz[ac.k] && a.suz[ac.k].has(v));
                    k.addEventListener('change', function() { set(v, k.checked); araCiz(); });
                    return e('label', { stil: 'display:flex;gap:6px;align-items:center;padding:2px 4px' }, [k, e('span', { metin: (v || '(boş)') + ' (' + sayi(adet.get(v)) + ')' })]);
                })));
            }
            kutu.appendChild(e('div', { stil: 'border:1px solid var(--i-cizgi,#ddd);border-radius:6px;padding:8px;margin:4px 0' }, [
                e('div', { stil: 'display:flex;align-items:center;margin-bottom:6px' }, [e('b', { metin: (ac.suzAd || ac.ad) + ' süzgeci' }), e('div', { sinif: 'i-bosluk' }),
                    kd('Kapat', '', function() { a.suzAcik = null; araCiz(); })])].concat(govdesi)));
        }
        // Başlıktaki kutu: bu sayfadaki yeniler (bütün süzgeç için üstteki "Süzülenlerin tümünü seç").
        const sayfaSec = (function() { const n = Math.max(1, Math.ceil(gorunen.length / 200)), sy = (a.sayfa >= 0 && a.sayfa < n) ? a.sayfa : 0;
            return gorunen.slice(sy * 200, (sy + 1) * 200).filter(function(i) { return l[i].buro == null; }); })();
        const tumu = e('input', { type: 'checkbox', 'aria-label': 'Bu sayfadaki yenilerin tümünü seç', title: 'Bu sayfadaki yeniler', disabled: ekleniyor || !sayfaSec.length });
        tumu.checked = sayfaSec.length > 0 && sayfaSec.every(function(i) { return a.secim.has(i); });
        tumu.addEventListener('change', function() { toplu(sayfaSec, tumu.checked); });
        const DURUM = { sirada: 'Sırada', calisiyor: 'Ekleniyor…', eklendi: '✔ Eklendi', hata: '✖ Eklenemedi' };
        const ARA_SAYFA = 200;
        const sayfaSayisi = Math.max(1, Math.ceil(gorunen.length / ARA_SAYFA));
        if (!(a.sayfa >= 0) || a.sayfa >= sayfaSayisi) a.sayfa = 0;
        const sayfadaki = gorunen.slice(a.sayfa * ARA_SAYFA, (a.sayfa + 1) * ARA_SAYFA);
        const satirlar = sayfadaki.map(function(i) {
            const x = l[i];
            const kutucuk = e('input', { type: 'checkbox', 'aria-label': x.birimAdi + ' ' + x.dosyaNo, disabled: ekleniyor || x.buro != null });
            kutucuk.checked = a.secim.has(i);
            kutucuk.addEventListener('change', function() { if (kutucuk.checked) a.secim.add(i); else a.secim.delete(i); araCiz(); });
            const ko = a.kuyrukOge && a.kuyrukOge.get(araAnahtar(x)), ed = ko && DURUM[ko.durum] ? ko.durum : null;
            const durum = ed && !(ed === 'eklendi' && x.buro != null && !ko.mesaj) ? DURUM[ed] + (ed === 'calisiyor' || ed === 'hata' ? (ko.mesaj ? ': ' + ko.mesaj : '') : '')
                : x.buro != null ? 'Büroda kayıtlı' : x.haric ? 'Hariç: ' + x.haric : 'Yeni';
            const acD = x.buro != null && window.__cuDosyaPenceresi
                ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Aç', title: 'Büro penceresini aç', onclick: function() { window.__cuDosyaPenceresi(x.buro); } }) : null;
            return e('tr', {}, [e('td', {}, [kutucuk]), e('td', { metin: x.birimAdi }), e('td', { metin: x.dosyaNo }), e('td', { metin: x.dosyaTur || '' }),
                e('td', { metin: x.acilis || '' }), e('td', { stil: x.haric && !ed && x.buro == null ? 'opacity:.7' : '' }, [durum, acD ? ' ' : null, acD])]);
        });
        const baslik = function(c) {
            return e('th', {}, [e('button', { type: 'button', sinif: 'i-dahasi' + (etkin(c) ? ' dolu' : ''), 'aria-expanded': a.suzAcik === c.k ? 'true' : 'false',
                title: c.ad + ': süzmek için tıklayın', stil: 'display:inline-flex;gap:4px;align-items:center;padding:0;font-weight:600',
                onclick: function(ev) { ev.preventDefault(); ev.stopPropagation(); a.suzAcik = a.suzAcik === c.k ? null : c.k;
                    try { araCiz(); } catch (x) { a.suzAcik = null; bildir('Süzgeç açılamadı: ' + x.message, 'hata'); } } }, [e('span', { metin: c.ad }), etkin(c) ? e('span', { sinif: 'nokta', title: 'Süzgeç var' }) : null, huni()])]);
        };
        kutu.appendChild(e('div', { 'data-ara-tablo': '1', stil: 'max-height:340px;overflow:auto;border:1px solid var(--i-cizgi,#ddd);border-radius:6px' }, [
            e('table', { sinif: 'dp-tablo' }, [e('thead', {}, [e('tr', {}, [e('th', {}, [tumu])].concat(SUT.map(baslik)))]),
                e('tbody', {}, satirlar.length ? satirlar : [e('tr', {}, [e('td', { colspan: '6', sinif: 'silik', stil: 'text-align:center;padding:16px', metin: 'Bu süzgece uyan dosya yok.' })])])])]));
        if (sayfaSayisi > 1) {
            const git = function(n) { a.sayfa = n; araCiz(); };
            kutu.appendChild(e('div', { stil: 'display:flex;gap:6px;align-items:center;justify-content:flex-end;margin-top:4px' }, [
                e('span', { metin: sayi(a.sayfa * ARA_SAYFA + 1) + '–' + sayi(Math.min(gorunen.length, (a.sayfa + 1) * ARA_SAYFA)) + ' / ' + sayi(gorunen.length) }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: '‹ Önceki', disabled: a.sayfa === 0, onclick: function() { git(a.sayfa - 1); } }),
                e('span', { metin: 'Sayfa ' + (a.sayfa + 1) + ' / ' + sayfaSayisi }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Sonraki ›', disabled: a.sayfa >= sayfaSayisi - 1, onclick: function() { git(a.sayfa + 1); } })]));
        }
        if (ekleniyor) return kutu;
        // Yalnız süzgeçte görünen seçili dosyalar eklenir (05.12.2026, kullanıcı: "filtreler ile kaldırmama rağmen altta
        // seçili 6554 dosyayı ekle diyor"); süzgeç dışında kalan seçim korunur ama eklenmez.
        const eklenecek = secilebilir.filter(function(i) { return a.secim.has(i); }), secili = eklenecek.length, disarida = seciliToplam - secili;
        const disNot = disarida > 0 ? e('div', { sinif: 'i-gt-not', metin: 'Süzgeç dışında kalan ' + sayi(disarida) + ' seçili dosya eklenmez.' }) : null;
        if (!a.secenekAcik) {
            kutu.appendChild(e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d ana', type: 'button', metin: 'Seçilen ' + sayi(secili) + ' dosyayı büroya ekle…', disabled: !secili || !window.__cuBuroyaEkle,
                onclick: function() { a.secenekAcik = true; araCiz(); } })]));
            if (disNot) kutu.appendChild(disNot);
            return kutu;
        }
        if (disNot) kutu.appendChild(disNot);
        const sk = e('div', { stil: 'margin-top:8px' });
        kutu.appendChild(e('div', { stil: 'font-weight:600;margin-top:8px', metin: 'Her dosya için UYAP\'tan alınacaklar' }));
        kutu.appendChild(sk);
        const kutular = window.__cuBuroyaEkle.secimKutulari(sk);
        kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'Dosyalar tek tek eklenir; her dosya seçilen bilgiler kadar istek ister (belgeler seçiliyse belge sayısı kadar). Çok dosyada uzun sürer.' }));
        if (mesaiMi()) kutu.appendChild(e('div', { sinif: 'i-gt-uyari', role: 'note', metin: MESAI_UYARISI }));
        kutu.appendChild(e('div', { sinif: 'i-eylem' }, [
            e('button', { sinif: 'i-d ana', type: 'button', metin: 'Başlat (' + sayi(secili) + ' dosya)', onclick: function() { araEkle(kutular.oku(), eklenecek); } }),
            e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { a.secenekAcik = false; araCiz(); } })]));
        return kutu;
    }
    // Dosya listesinin en son alındığı zaman: (metin, kaç saat önce | null).
    function listeZamaniBilgisi(z) {
        if (!z || !z.zaman) return { metin: 'Açık dosyalarınız UYAP\'tan henüz hiç alınmadı.', saat: null };
        const t = new Date(z.zaman);
        if (isNaN(t.getTime())) return { metin: 'Açık dosyalarınızın UYAP\'tan en son alındığı zaman okunamadı.', saat: null };
        const dk = Math.max(0, Math.round((Date.now() - t.getTime()) / 60000));
        const once = dk < 1 ? 'az önce' : dk < 60 ? dk + ' dakika önce' : dk < 48 * 60 ? Math.round(dk / 60) + ' saat önce' : Math.round(dk / 1440) + ' gün önce';
        const saat = String(t.getHours()).padStart(2, '0') + ':' + String(t.getMinutes()).padStart(2, '0');
        const gun = gunMetni(z.zaman.slice(0, 10));
        const metin = z.yaklasik
            ? 'Dosyalar en son ' + gun + ' ' + saat + '\'te (' + once + ') güncellendi; açık dosyalarınızın tam olarak alındığı zaman kayıtlı değil.'
            : 'Açık dosyalarınız UYAP\'tan en son ' + gun + ' ' + saat + '\'te (' + once + ') alındı' + (z.alinan != null ? ': ' + sayi(z.alinan) + ' dosya.' : '.');
        return { metin: metin, saat: dk / 60 };
    }
    // İlk üçü birden: yeni ve kapanan dosyalar da aransın mı? İki seçenek, tahminleriyle; açık dosyalar yakın zamanda
    // (24 saat içinde) alındıysa "Hayır" öne çıkar.
    function dlHepsiOnayi(o) {
        const t = o.t, x = o.eksik;
        const z = listeZamaniBilgisi(t.liste_zamani);
        const yakin = z.saat != null && z.saat < 24 && !(t.liste_zamani && t.liste_zamani.yaklasik);
        const eksikYok = !x || !x.hedef;
        const secenek = function(baslik, aciklama, dugme) {
            return e('div', { sinif: 'i-gt-secenek' }, [e('div', {}, [e('b', { metin: baslik }), e('div', { sinif: 'i-gt-not', metin: aciklama })]), dugme]);
        };
        return e('div', { sinif: 'i-gt', role: 'region', 'aria-label': o.ad }, [
            e('div', { stil: 'font-weight:600;margin-bottom:6px', metin: o.ad + ' — ' + kapsamSoz() + ' ' + sayi(t.dosya) + ' dosya' }),
            e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: z.metin }),
            e('div', { stil: 'font-weight:600;margin:8px 0 6px', metin: 'Yeni açılan ve kapanan dosyalar da aransın mı?' }),
            secenek('Evet, onları da al',
                'Bütün açık dosyalarınız UYAP\'tan listelenir: yeni açılanlar eklenir, kapananlar işaretlenir. Ardından ' + kapsamSoz() + ' ' + sayi(t.dosya) + ' dosyadan '
                    + sayi(t.hedef) + ' açık dosyanın eksik taraf ve takip türü bilgileri alınır: en az ' + sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.',
                e('button', { sinif: 'i-d' + (yakin ? '' : ' ana'), type: 'button', metin: 'Evet, onları da al', onclick: function() { dlBaslat('hepsi'); } })),
            secenek('Hayır, yalnız eksikleri al',
                eksikYok ? kapsamSoz(true) + ' açık dosyaların hiçbirinde eksik yok; UYAP\'a istek gerekmiyor.'
                    : 'Yeni ve kapanan dosyalar aranmaz. Süzgeçteki ' + sayi(x.hedef) + ' açık dosyanın eksik taraf ve takip türü bilgileri, ekrandaki sırayla alınır: ≈ '
                        + sayi(x.istek) + ' istek, ' + sureYazisi(x.sure_sn) + '.',
                e('button', { sinif: 'i-d' + (yakin && !eksikYok ? ' ana' : ''), type: 'button', metin: 'Hayır, yalnız eksikleri al', disabled: eksikYok,
                    onclick: function() { dlBaslat('eksik'); } })),
            e('div', { sinif: 'i-gt-not', metin: 'Tebligatlar bu işlemle alınmaz ("Tebligatlar…" ayrı bir iştir); kesinleşme durumu Kesinleştirme sekmesinden alınır.' }),
            mesaiMi() ? e('div', { sinif: 'i-gt-uyari', role: 'note',
                metin: MESAI_UYARISI }) : null,
            e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { d.dl.onay = null; dlCiz(); } })])
        ]);
    }
    // Onay kutusu: ne yapılacağı, kaç dosya / istek, tahmini süre; mesai saatindeyse uyarı.
    function dlOnayKutusu(o) {
        if (o.mod === 'hepsi' && o.eksik) return dlHepsiOnayi(o);
        const t = o.t;
        const satirlar = [];
        let bos_ = false;
        if (o.mod === 'liste') {
            satirlar.push(listeZamaniBilgisi(t.liste_zamani).metin);
            satirlar.push('UYAP\'taki bütün açık icra dosyalarınız listelenecek: yeni açılanlar eklenir, kapananlar işaretlenir. En az ' + sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.');
            satirlar.push('Kapanan dosyalar ve yeni gelen dosyaların takip türü için dosya başına ek istek gider.');
        } else if (o.mod === 'hepsi') {
            satirlar.push('Dosya listesi alınacak, ardından ' + kapsamSoz() + ' ' + sayi(t.dosya) + ' dosyadan ' + sayi(t.hedef) + ' açık dosyanın eksik bilgileri: en az '
                + sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.');
            satirlar.push('Yeni ve kapanan dosyalar için ek istek gider.');
        } else if (!t.hedef) {
            bos_ = true;
            satirlar.push(kapsamSoz(true) + ' ' + sayi(t.dosya) + ' dosyanın hiçbirinde eksik yok; UYAP\'a istek gerekmiyor.');
        } else {
            satirlar.push(kapsamSoz(true) + ' ' + sayi(t.dosya) + ' dosyadan ' + sayi(t.hedef) + ' dosyaya istek gidecek: ≈ ' + sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.');
            satirlar.push('Diğer ' + sayi(t.dosya - t.hedef) + ' dosyada bu bilgi zaten tam; onlara istek gitmez.');
        }
        const ayrinti = [];
        if (o.mod !== 'liste' && t.hedef) {
            if (o.mod !== 'taraf' || t.takip) ayrinti.push('takip türü alınmamış: ' + sayi(t.takip));
            if (o.mod !== 'takip') ayrinti.push('tarafı eksik: ' + sayi(t.taraf_tum), 'borçlu kimliği eksik: ' + sayi(t.taraf_kimliksiz),
                'vekilleri alınmamış: ' + sayi(t.vekil_okunmamis || 0));
        }
        if (o.avukat) satirlar.push(o.avukat);
        const kapsam = o.mod === 'liste' ? 'bütün açık dosyalar (süzgeç uygulanmaz)' : '' + kapsamSoz() + ' ' + sayi(t.dosya) + ' dosya';
        const kutu = e('div', { sinif: 'i-gt', role: 'region', 'aria-label': o.ad }, [
            e('div', { stil: 'font-weight:600;margin-bottom:6px', metin: o.ad + ' — ' + kapsam }),
            e('div', {}, satirlar.map(function(m) { return e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: m }); })),
            ayrinti.length ? e('div', { sinif: 'i-gt-not', stil: 'margin-top:4px', metin: 'Ayrıntı: ' + ayrinti.join(' · ') }) : null,
            !bos_ && mesaiMi() ? e('div', { sinif: 'i-gt-uyari', role: 'note',
                metin: MESAI_UYARISI }) : null,
            e('div', { sinif: 'i-eylem' }, bos_ ? [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Kapat', onclick: function() { d.dl.onay = null; dlCiz(); } })
            ] : [
                e('button', { sinif: 'i-d ana', type: 'button', metin: o.mod === 'liste' ? 'Başlat' : 'Başlat (' + sayi(t.hedef) + ' dosya)', onclick: function() { dlBaslat(o.mod); } }),
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { d.dl.onay = null; dlCiz(); } })
            ])
        ]);
        return kutu;
    }

    function dlCiz() {
        const odakVardi = !!(document.activeElement && document.activeElement.closest && document.activeElement.closest('.i-dlp'));
        // Aynı liste yeniden çiziliyorsa (dosya paneli, onay kutusu, tarama durumu) kaydırma yeri korunur; süzgeç, sıra
        // ya da sayfa değiştiyse baştan başlar.
        const eskiAna = govde.querySelector('.i-ana');
        const imza = dlSorgusu();
        const yer = eskiAna && d.dl.cizimImzasi === imza ? eskiAna.scrollTop : 0;
        d.dl.cizimImzasi = imza;
        bos(govde);
        dlAcilirKaldir();
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const f = d.dl.filtre, l = d.dl.liste;
        const yenile = function() { f.sayfa = 1; yukle(); };

        // Başlık satırı: dosya sayısı + güncelleme düğmeleri (toplu tarama paneli bunun altına yerleşir).
        const suruyor = gtSuruyor();
        const dugme = function(mod, title, birincil) {
            return e('button', { sinif: 'i-d m-ek' + (birincil ? ' ana' : ''), type: 'button', metin: DL_KISA[mod], 'aria-label': DL_TURLER[mod],
                title: suruyor ? SUREN_IS_IPUCU : title, 'data-is': mod,
                disabled: suruyor, 'aria-pressed': d.dl.onay && d.dl.onay.mod === mod ? 'true' : null, onclick: function() { dlGuncelle(mod); } });
        };
        const planAcik = tebPlanGecerli();
        ana.appendChild(e('div', { sinif: 'i-arac' }, [
            e('div', { sinif: 'i-dl-sayi', role: 'status' }, l ? [e('b', { metin: sayi(l.toplam) }), ' dosya listeleniyor',
                l.genel_toplam != null && l.genel_toplam !== l.toplam ? e('span', { sinif: 'alt', metin: ' · büroda kayıtlı toplam ' + sayi(l.genel_toplam) + ' icra dosyası' }) : null] : []),
            e('div', { sinif: 'i-bosluk' }), mAracDugmesi(ana),
            e('div', { sinif: 'i-is-grubu m-ek', role: 'group', 'aria-label': 'UYAP\'tan al' }, [
                e('span', { sinif: 'i-is-etiket', metin: 'UYAP\'tan al:' }),
                e('button', { sinif: 'i-d m-ek', type: 'button', metin: 'Dosya ara ve ekle…', 'aria-pressed': d.dl.ara ? 'true' : null,
                    title: 'İcra dairesine ve açılış tarihine göre UYAP\'ta listeler (kaydetmeden); seçtiklerinizi büroya ekler. Hariç tutma kuralı (banka alacakları, MTS…) buradan düzenlenir.',
                    onclick: araAc }),
                dugme('liste', 'Bütün açık icra dosyalarınız UYAP\'tan listelenir: yeni açılanlar eklenir, kapananlar işaretlenir. Süzgeç uygulanmaz (500 dosyada 1 istek).'),
                dugme('taraf', kapsamSoz(true) + ' dosyalardan tarafı, borçlu kimliği (TCKN / vergi no) ya da vekili eksik olanların alacaklı, borçlu ve vekil bilgileri alınır (dosya başına 1–2 istek). Bilgisi tam olan dosyaya istek gitmez.'),
                dugme('takip', kapsamSoz(true) + ' dosyalardan takip türü, yolu ve şekli henüz alınmamış olanlar (dosya başına 1 istek; bir kez alınır). Kesinleşme süresi buna göre seçilir.'),
                dugme('hepsi', 'İlk üç işi sırayla yapar; yeni ve kapanan dosyaların aranıp aranmayacağı başlamadan sorulur. Tebligatlar ayrı bir iştir (yandaki düğme); kesinleşme durumu Kesinleştirme sekmesinden alınır.', true),
                e('button', { sinif: 'i-d m-ek', type: 'button', metin: 'Tebligatlar…', 'aria-label': 'Tebligatları UYAP\'tan al', 'data-is': 'tebligat', disabled: suruyor,
                    'aria-pressed': planAcik && d.tebPlan.is !== 'haciz' ? 'true' : null,
                    title: suruyor ? SUREN_IS_IPUCU : 'Seçili (seçim yoksa süzgeçteki) dosyaların tebligat evrakları UYAP\'tan alınır, barkodlar PTT\'de sorgulanır (dosya başına en az 2 istek). Tebligatı hiç alınmamış dosyalar da buradan alınır. Başlamadan önce istek sayısı ve süre gösterilir.',
                    onclick: tebPlanAc }),
                e('button', { sinif: 'i-d m-ek', type: 'button', metin: 'Haciz durumu…', 'aria-label': 'Haciz durumunu UYAP\'tan al', 'data-is': 'haciz', disabled: suruyor,
                    'aria-pressed': planAcik && d.tebPlan.is === 'haciz' ? 'true' : null,
                    title: suruyor ? SUREN_IS_IPUCU : 'Seçili (seçim yoksa süzgeçteki) dosyaların evrak listesi alınır; tebligatlar ve haciz adımları (talep, karar, işlem, cevap) güncellenir, gereken haciz belgeleri okunur. Başlamadan önce istek sayısı ve okunacak belgeler gösterilir.',
                    onclick: hacizPlanAc })
            ])
        ]));
        if (d.dl.ara) ana.appendChild(araKutusu());
        if (d.dl.onay) ana.appendChild(dlOnayKutusu(d.dl.onay));
        if (planAcik) ana.appendChild(tebPlanKutusu(d.tebPlan));
        if (gtGorunsun()) ana.appendChild(gtPaneli());

        // Durum ve tarih aralıkları
        const tarih = function(k, ad) {
            const t = e('input', { type: 'date', value: f[k], title: ad, 'aria-label': ad });
            t.addEventListener('change', function() { if (!tarihTamMi(t.value)) return; f[k] = t.value; yenile(); });
            return t;
        };
        const alan = function(ad, cocuklar) { return e('div', { sinif: 'i-dl-alan' }, [e('span', { metin: ad })].concat(cocuklar)); };
        const sira = dlSiraEsitle();
        const tarihSuzgecleri = dlTarihSuzgecleri();
        const suzgecSayisi = sira.length + tarihSuzgecleri.length;
        const herhangi = suzgecSayisi > 0;
        const temizle = dlTumunuTemizle;
        // Yıl / ay düğmesi: seçim varsa özetini gösterir ("2025, 2024 · Mart").
        const yilAyDugmesi = function(onEk) {
            const cy = DL_YILAY[onEk + '_yil'], ca = DL_YILAY[onEk + '_ay'];
            const ozet = [f[cy.k] ? dlSuzgecOzeti(cy) : '', f[ca.k] ? dlSuzgecOzeti(ca) : ''].filter(Boolean).join(' · ');
            const id = onEk + '_ya';
            return e('button', { type: 'button', sinif: 'i-d i-dl-yilay' + (ozet ? ' dolu' : ''), 'data-dl': id, 'aria-haspopup': 'dialog',
                'aria-expanded': d.dl.acik === id ? 'true' : 'false', title: 'Yıla ve aya göre süz (birden çok yıl / ay seçilebilir; yalnız ay da olur)',
                onclick: function() { dlAc(id); } }, [e('span', { metin: ozet || 'Yıl / ay' }), huni()]);
        };
        ana.appendChild(e('div', { sinif: 'i-dl-suzgec m-ek', role: 'group', 'aria-label': 'Süzgeçler' }, [
            alan('Dosya durumu', [e('div', { sinif: 'i-seg' }, DL_DURUMLAR.map(function(x) {
                return e('button', { type: 'button', sinif: f.durum === x[0] ? 'on' : '', 'aria-pressed': f.durum === x[0] ? 'true' : 'false', metin: x[1],
                    onclick: function() { f.durum = x[0]; yenile(); } });
            }))]),
            alan('Büro durumu', [e('div', { sinif: 'i-seg', title: 'İşlemde: pasife alınmamış dosyalar (aktif ve beklemede). Seçim bu bilgisayarda hatırlanır.' }, DL_BURO.map(function(x) {
                return e('button', { type: 'button', sinif: (f.buro || '') === x[0] ? 'on' : '', 'aria-pressed': (f.buro || '') === x[0] ? 'true' : 'false', metin: x[1],
                    onclick: function() { f.buro = x[0]; dlYerelYaz('buro', x[0]); yenile(); } });
            }))]),
            alan('Özel durumlu', [e('div', { sinif: 'i-seg', title: 'Borçlusunda itiraz / dava, vefat, vasi, konkordato, iflas, tehir-i icra, tedbir ya da durdurma olan dosyalar. Seçim bu bilgisayarda hatırlanır.' }, DL_OZEL_G.map(function(x) {
                return e('button', { type: 'button', sinif: (f.ozel_g || '') === x[0] ? 'on' : '', 'aria-pressed': (f.ozel_g || '') === x[0] ? 'true' : 'false', metin: x[1],
                    onclick: function() { f.ozel_g = x[0]; dlYerelYaz('ozel_g', x[0]); yenile(); } });
            }))]),
            alan('Açılış tarihi', [e('div', { sinif: 'i-dl-tarih' }, [tarih('acilis_bas', 'Açılış tarihi: başlangıç'), '–', tarih('acilis_son', 'Açılış tarihi: bitiş'),
                yilAyDugmesi('acilis')])]),
            f.durum === 'kapali' ? alan('Kapanış tarihi', [e('div', { sinif: 'i-dl-tarih' },
                [tarih('kapanis_bas', 'Kapanış tarihi: başlangıç'), '–', tarih('kapanis_son', 'Kapanış tarihi: bitiş'), yilAyDugmesi('kapanis')])]) : null,
            e('div', { sinif: 'i-dl-suzgec-sag' }, [
                e('button', { type: 'button', sinif: 'i-d' + (herhangi ? ' dolu' : ''), 'data-dl': 'suzgecler', 'aria-haspopup': 'dialog',
                    'aria-expanded': d.dl.acik === 'suzgecler' ? 'true' : 'false',
                    title: 'Konan süzgeçler: kaldırın ya da sürükleyerek sırasını değiştirin (üstteki alttakini kapsar)',
                    onclick: function() { dlAc('suzgecler'); } }, [huni(), e('span', { metin: 'Süzgeçler' + (suzgecSayisi ? ' (' + suzgecSayisi + ')' : '') })]),
                herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', stil: 'padding:6px 0', metin: 'Süzgeçleri kaldır', onclick: temizle }) : null
            ])
        ]));
        // Güncelleme süzgeci (1.12.2026): yalnız seçilen güncellemede değişen dosyalar (açık ve kapalı).
        if (d.dl.guncelleme) {
            const g = d.dl.guncelleme;
            ana.appendChild(e('div', { sinif: 'i-secili i-dl-secili i-dl-guncelleme' }, [e('span', { metin: 'Süzgeç:' }), e('span', { sinif: 'et' }, [
                e('button', { type: 'button', sinif: 'et-ad', title: 'Bu güncellemenin değişikliklerini göster', onclick: function() { degisimAc(g.id); } },
                    [e('span', { metin: 'Güncellemede değişenler:' }), e('b', { metin: g.ad })]),
                e('button', { type: 'button', sinif: 'et-x', metin: '✕', title: 'Güncelleme süzgecini kaldır', 'aria-label': 'Güncelleme süzgecini kaldır',
                    onclick: function() { d.dl.guncelleme = null; f.sayfa = 1; yukle(); } })])]));
        }
        // Konan süzgeçler (Süreçler sekmesindeki gibi): sırayla etiketler; ✕ ile kaldırılır, etikete basınca Süzgeçler açılır.
        if (herhangi) {
            const etiketler = tarihSuzgecleri.map(function(t) { return { ad: t.ad, metin: t.metin, kaldir: function() { t.kaldir(); f.sayfa = 1; yukle(); } }; })
                .concat(sira.map(function(k) {
                    const c = DL_SUZGECLER.find(function(x) { return x.k === k; });
                    return { ad: c.ad, metin: dlSuzgecOzeti(c), kaldir: function() { dlSuzgecKaldir(k); } };
                }));
            ana.appendChild(e('div', { sinif: 'i-secili i-dl-secili' }, [e('span', { metin: 'Süzgeç:' })].concat(etiketler.map(function(x, i) {
                return e('span', { sinif: 'et' }, [
                    e('button', { type: 'button', sinif: 'et-ad', title: 'Süzgeçleri göster (sırası ve kaldırma)', onclick: function() { dlAc('suzgecler'); } },
                        [e('span', { metin: x.ad + ':' }), e('b', { metin: x.metin })]),
                    e('button', { type: 'button', sinif: 'et-x', metin: '✕', title: x.ad + ' süzgecini kaldır', 'aria-label': x.ad + ' süzgecini kaldır', onclick: x.kaldir })
                ]);
            }))));
        }
        ana.appendChild(ekranIpucu([
            'Büroda kayıtlı icra dosyaları. Süzmek ya da sıralamak için sütun başlığına tıklayın.',
            '"Tarafımız" sütunu dosyada kimin vekili olduğumuzu gösterir (alacaklı vekili, borçlu vekili, 3. kişi vekili…).'
        ], [l && l.avukat_bilinmiyor ? '"Tarafımız" sütunu boş: e-imza sahibi avukatın adı henüz bilinmiyor; program UYAP\'a e-imzayla bir sonraki girişte kendiliğinden kaydeder.' : null]));

        // Tablo
        const sutunlar = DL_SUTUN.filter(function(c) { return !(c.kapali && f.durum === 'acik') && (!c.avukat || avukatSutunu(l)); });
        const basliklar = sutunlar.map(function(c) {
            const id = c.k || c.s;
            // Sütunun süzgeci (Dosya No'da yıl; tarih sütunlarında aralık ve yıl / ay da sayılır).
            const dolu = !!(c.k && f[c.k]) || (id === 'dosya_no' && !!f.yil)
                || (id === 'acilis' && !!(f.acilis_bas || f.acilis_son || f.acilis_yil || f.acilis_ay))
                || (id === 'kapanis' && !!(f.kapanis_bas || f.kapanis_son || f.kapanis_yil || f.kapanis_ay));
            const ok = f.sirala === c.s ? (f.yon === 'azalan' ? '↓' : '↑') : '';
            return e('th', {}, [e('button', { type: 'button', sinif: dolu ? 'dolu' : '', 'data-dl': id,
                'aria-expanded': d.dl.acik === id ? 'true' : 'false', 'aria-haspopup': 'dialog', title: c.ad + ': süzmek ya da sıralamak için tıklayın',
                onclick: function() { dlAc(c); } },
                [e('span', { metin: c.ad }), ok ? e('span', { sinif: 'ok', metin: ok }) : null,
                 dolu ? e('span', { sinif: 'nokta', title: 'Süzgeç var' }) : null, huni()])]);
        });
        const tablo = e('table', { sinif: 'dl' }, [e('thead', {}, [e('tr', {}, basliklar)])]);
        const silik = function(m, t) { return e('span', { sinif: 'silik', metin: m, title: t }); };
        const coklu = function(liste) {
            if (!liste || !liste.length) return [silik('—')];
            return [ikiSatir(liste[0], liste.length - 1)];
        };
        const hucre = function(c, s) {
            switch (c.k || c.s) {
                case 'birim': return e('td', { sinif: 'tek', title: s.birim }, [ikiSatir(s.birim, 0)]);
                case 'dosya_no': return e('td', { sinif: 'say' }, [e('span', { sinif: 'dno', metin: s.dosya_no })]);
                case 'dosya_tur': return e('td', { sinif: 'tek', title: s.mts_kaynakli ? s.dosya_turu + ': Merkezi Takip Sistemi\'nden icra dairesine geçmiş dosya' : s.dosya_turu },
                    [s.dosya_turu || silik('—')]);
                case 'alacakli': return e('td', { sinif: 'tek', title: s.alacaklilar.join('\n') }, coklu(s.alacaklilar));
                case 'borclu': return e('td', { sinif: 'tek', title: s.borclular.join('\n') }, coklu(s.borclular));
                case 'rol': {
                    // Rol türü + vekili olunan taraf(lar)ın adı (kullanıcı isteği 20.11.2026).
                    if (!s.rol) return e('td', {}, [silik('—', l.avukat_bilinmiyor ? 'E-imza sahibi avukatın adı henüz tanımlı değil' : 'Avukatın adı bu dosyanın vekil listelerinde yok')]);
                    const tr = s.rol_taraflar || [];
                    return e('td', { sinif: 'rol', title: s.rol_etiket + (tr.length ? ': ' + tr.join(', ') : '') }, [
                        e('span', { sinif: 'chip', stil: '--r:' + (DL_ROL_RENK[s.rol] || '#8a877e'), metin: s.rol_etiket }),
                        tr.length ? e('div', { sinif: 'rol-taraf' }, [tr[0], tr.length > 1 ? e('span', { sinif: 'fazla', metin: '+' + (tr.length - 1) }) : null]) : null
                    ]);
                }
                case 'buro_durum': {
                    const ton = s.islem_durumu === 'pasif' ? 'kritik' : s.islem_durumu === 'beklemede' ? 'uyari' : 'iyi';
                    const ad = s.islem_durumu === 'pasif' ? 'Pasif' : s.islem_durumu === 'beklemede' ? 'Beklemede' : 'Aktif';
                    return e('td', { title: (s.islem_durumu_etiket || ad) + (s.islem_notu ? ': ' + s.islem_notu : '') },
                        [e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-' + ton + '-zemin);color:var(--cu-d-' + ton + '-yazi)', metin: ad })]);
                }
                case 'ozel': {
                    const o = s.ozel || [];
                    if (!o.length) return e('td', {}, [silik('—')]);
                    const m = o.map(function(x) { return x.etiket; }).join(', ');
                    return e('td', { sinif: 'tek', title: 'Borçlunun özel durumu: ' + m }, [e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-uyari-zemin);color:var(--cu-d-uyari-yazi)', metin: m })]);
                }
                case 'avukat': return avukatHucresi(s.avukatlar, l);
                case 'takip_turu': return e('td', {}, [s.takip_turu || silik('—', 'Takip türü UYAP\'tan henüz alınmadı')]);
                case 'takip_yolu': return e('td', { sinif: 'tek', title: s.takip_yolu }, [s.takip_yolu || silik('—', 'Takip yolu UYAP\'tan henüz alınmadı')]);
                case 'takip_sekli': return e('td', { sinif: 'tek', title: s.takip_sekli }, [s.takip_sekli || silik('—', 'Takip şekli UYAP\'tan henüz alınmadı')]);
                case 'acilis': return e('td', { sinif: 'say' }, [s.acilis_tarihi ? gunMetni(s.acilis_tarihi) : silik('—')]);
                case 'kapanis': return e('td', { sinif: 'say', title: s.kapanis_sebebi || s.durum || '' },
                    [s.acik ? silik('—') : s.kapanis_tarihi ? gunMetni(s.kapanis_tarihi) : silik(s.durum || 'Kapalı', 'Durum metninde kapanış günü yok')]);
            }
            return e('td', {});
        };
        tablo.tHead.rows[0].insertBefore(sayfaSecimBasligi('i-dosya-sec', 'Bu sayfadaki dosyaları seç'), tablo.tHead.rows[0].firstChild);
        if (!l || !l.satirlar.length) {
            tablo.appendChild(e('tbody', {}, [e('tr', {}, [e('td', { colspan: String(sutunlar.length + 1), sinif: 'silik', stil: 'text-align:center;padding:26px' },
                [!l ? 'Yükleniyor…' : !l.genel_toplam && !herhangi
                    ? 'Büroda henüz kayıtlı dosya yok. ' + (dar() ? '"Araçlar" menüsündeki' : 'Yukarıdaki') + ' "UYAP\'tan al: Yeni ve kapanan dosyalar" ile açık dosyalarınızı alın.'
                    : 'Bu süzgece uyan dosya yok. ',
                 l && herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', onclick: temizle }) : null])])]));
        } else {
            l.satirlar.forEach(function(s) {
                const tr = hucreEtiketle(e('tr', {}, sutunlar.map(function(c) { return hucre(c, s); })), sutunlar);
                tr.insertBefore(secimHucresi(d.secim.has(s.dosya), 'Dosyayı seç: ' + s.dosya_no, function(v) { if (v) d.secim.add(s.dosya); else d.secim.delete(s.dosya); secimYaz(); },
                    'i-dosya-sec', { 'data-dosya': String(s.dosya) }), tr.firstChild);
                tablo.appendChild(e('tbody', { sinif: 'tik' + (d.secili && d.secili.id === s.dosya ? ' sec' : ''), onclick: function() { dosyaAc(s.dosya); } }, [tr]));
            });
        }
        ana.appendChild(satirSecimCubugu(l ? l.toplam : 0, 'dosya', async function() {
            (await istek('dosyalar_kimlikleri?' + dlSorgusu(true) + '&mod=')).forEach(function(x) { d.secim.add(x); });
            secimYaz();
        }, function() { d.secim.clear(); secimYaz(); }));
        ana.appendChild(tabloKutusu(tablo, 'dosyalar'));
        if (l && l.toplam > l.boyut) {
            const son = Math.max(1, Math.ceil(l.toplam / l.boyut));
            const git = function(n) { return function() { f.sayfa = n; yukle(); }; };
            ana.appendChild(e('div', { sinif: 'i-sayfa' }, [
                e('span', { metin: ((l.sayfa - 1) * l.boyut + 1) + '–' + Math.min(l.toplam, l.sayfa * l.boyut) + ' / ' + l.toplam + ' dosya gösteriliyor' }),
                e('span', {}, [
                    e('button', { sinif: 'i-d kucuk', metin: '‹ Önceki', disabled: l.sayfa <= 1, onclick: git(l.sayfa - 1) }), ' ', l.sayfa + ' / ' + son, ' ',
                    e('button', { sinif: 'i-d kucuk', metin: 'Sonraki ›', disabled: l.sayfa >= son, onclick: git(l.sayfa + 1) })
                ])
            ]));
        }
        if (d.secili) panelCiz();
        // Panel eklendikten sonra (genişlik değişir) eski yere dön; bu kaydırma süzgeç penceresini kapatmasın.
        let kendiKaydirma = false;
        if (yer > 0) { kendiKaydirma = true; ana.scrollTop = yer; setTimeout(function() { kendiKaydirma = false; }, 200); }
        ana.addEventListener('scroll', function() { if (kendiKaydirma) { kendiKaydirma = false; return; } if (d.dl.acik) dlKapat(); });
        if (d.dl.acik) dlAcilirCiz(odakVardi);
    }

    // ── Kesinleştirme (22.11.2026; kullanıcı notu Desktop\süreçler\kesinleştirme sekmesi.md) ──
    // Borçlu başına satır (src/icra_kesinlestirme.rs): yalnız alacaklı vekili olduğumuz "İcra Dosyası" türündeki açık
    // dosyalar (talimat, iflas, MTS ve ihtiyati haciz hariç). Üstte durum grupları (adetli; basınca süzer). Süzgeç
    // pencereleri Dosya Listesi ile ortak (D()). Düğmeler: "Kesinleşmeyi UYAP'tan oku" (dosya başına 1 istek; sorgu
    // yapmadan, UYAP'ın kesinleşen borçlu listesinden) ve "Kesinleştirme talebi gönder" (Takibin Kesinleşmesi genel
    // talebi, e-imzalı; önce onay kutusu). Daire kendiliğinden kesinleştirebildiği için her talepten önce UYAP'a sorulur.
    const KS_SUTUN = [
        { ad: 'İcra Dairesi', k: 'birim', s: 'birim' },
        { ad: 'Dosya No', k: 'dosya_no', s: 'dosya_no' },
        { ad: 'Alacaklı', k: 'alacakli', s: 'alacakli' },
        { ad: 'Borçlu', k: 'borclu', s: 'borclu' },
        // Dosyada vekil avukatlarımız (çok avukatlı oturum, 14.12.2026; yalnız birden çok avukat varken görünür).
        { ad: 'Avukat', k: 'avukat', s: 'avukat', kodlu: true, avukat: true },
        // Kullanıcının ilk bakacağı sütun soldadır (1.12.2026; 1366 genişlikte sağdaki sütunlar kayınca görünmüyordu).
        { ad: 'Durum', k: 'grup', s: 'grup', kodlu: true },
        { ad: 'Takip Yolu', k: 'takip_yolu', s: 'takip_yolu' },
        { ad: 'Aşama', k: 'asama', s: 'asama', kodlu: true },
        { ad: 'Ödeme Emri Tebligatı', k: 'mazbata', s: 'mazbata', kodlu: true },
        { ad: 'Kesinleşme', s: 'kesinlesme', tarih: true,
          not: 'Programın hesapladığı kesinleşme gününe göre sıralayın (tebliğ tarihi + takip türünün kesinleşme süresi; mazbata dönmeden hesaplanmaz).' },
        { ad: 'UYAP\'ta Kesinleşme', k: 'uyap', s: 'uyap', kodlu: true,
          not: 'Takibin UYAP\'ta kesinleşip kesinleşmediği. "Kesinleşme: Durumu UYAP\'tan al" ile yenilenir; icra dairesi kendiliğinden de kesinleştirebilir.' },
        { ad: 'Kesinleştirme Talebi', k: 'talep', s: 'talep', kodlu: true,
          not: 'Bu programdan gönderilen "Takibin Kesinleşmesi" talebi ve sonucu.' },
        { ad: 'Yeniden Tebliğ', k: 'yeniden', s: 'yeniden', kodlu: true,
          not: 'Ödeme emri iade dönen borçlu: Mernis adresi ilk giden tebligatın adresiyle aynıysa 21/2 şerhli, farklıysa Mernis adresine normal tebligat.' },
        { ad: 'Açılış', s: 'acilis', tarih: true }
    ];
    const KS_SUZGECLER = KS_SUTUN.filter(function(c) { return c.k; }).concat([DL_YIL, DL_YILAY.acilis_yil, DL_YILAY.acilis_ay]);
    function ksFiltreBos() {
        const f = { acilis_bas: '', acilis_son: '', sirala: '', yon: 'artan', sayfa: 1, sira: [] };
        KS_SUZGECLER.forEach(function(c) { f[c.k] = ''; });
        return f;
    }
    d.ks = { secim: new Set(), filtre: ksFiltreBos(), liste: null, acik: null, yazi: '', onay: null, cizimImzasi: '',
             sutun: KS_SUTUN, suzgecler: KS_SUZGECLER, bos: ksFiltreBos };
    const KS_GRUP_RENK = { kesinlestirilebilir: 'var(--i-vurgu)', talep_sonucsuz: '#b84444', talep_gonderildi: '#3f7fa3',
                           sure_isliyor: '#b8901f', bekleniyor: '#8a877e', uyap_kesinlesti: '#4f8a57', fiilen_kesinlesti: '#4f8a57', durdu: '#7a5fb0' };
    // KS_ISLER: işin tam adı (kutu başlığı, okuyucu adı); KS_KISA: araç çubuğunda grup etiketinin ("Kesinleşme:",
    // "İade dönenler:") yanındaki düğme yazısı. "…" = önce onay kutusu açılır.
    const KS_ISLER = { kesinlesme: 'Kesinleşme durumunu UYAP\'tan al', talep: 'Kesinleştirme talebi gönder',
                       mernis: 'İade dönenlerin Mernis adresini sorgula', teblig: 'Yeniden tebliğ talebi gönder (ücretli)' };
    const KS_KISA = { kesinlesme: 'Durumu UYAP\'tan al', talep: 'Talep gönder…',
                      mernis: 'Mernis adresini sorgula', teblig: 'Yeniden tebliğ talebi gönder… (ücretli)' };
    const KS_MOD = { talep: 'kesinlestirme_talebi', kesinlesme: 'kesinlesme', mernis: 'mernis', teblig: 'yeniden_teblig' };

    // Başlatmadan önce tahmin (kaç dosya / borçlu, kaç istek, ne kadar sürer); kullanıcı onaylayınca gider.
    async function ksGuncelle(is) {
        if (gtSuruyor()) { d.gtAcik = true; gtCiz(); return; }
        try { d.ks.onay = { is: is, t: await istek('kesinlestirme_istek?' + dlSorgusu(true) + '&is=' + is, d.ks.secim.size ? { secim: Array.from(d.ks.secim) } : undefined) }; }
        catch (x) { bildir(x.message, 'hata'); return; }
        ksCiz();
    }
    // Seçili borçluları "UYAP'ta kesinleşmiş" diye işaretler (13.12.2026; mazbatayı UYAP'ta elle bağlayıp kesinleştirdiyseniz).
    // UYAP'a istek atmaz; sonraki UYAP okuması kesinleşen listesinde görmese de kesinleşmiş kalır.
    async function ksElleKesinlesti() {
        const secim = Array.from(d.ks.secim);
        if (!secim.length) { bildir('Önce listeden borçluları seçin.'); return; }
        try {
            const v = await istek('kesinlesti_isaretle', { borclular: secim });
            d.ks.secim.clear();
            bildir(sayi(v.isaretlenen) + ' borçlu UYAP\'ta kesinleşmiş olarak işaretlendi.', 'tamam');
        } catch (x) { bildir(x.message, 'hata'); }
        yukle();
    }
    async function ksBaslat(is) {
        d.ks.onay = null;
        try {
            const secili = d.ks.secim.size > 0;
            const k = await istek('kesinlestirme_kimlikleri?' + dlSorgusu(true) + '&is=' + is, secili ? { secim: Array.from(d.ks.secim) } : undefined);
            if (!k.dosyalar.length) { bildir((secili ? 'Seçili borçlularda' : 'Süzgeçte') + ' bu işe uygun borçlu yok.'); ksCiz(); return; }
            const govde = { mod: KS_MOD[is], dosyalar: k.dosyalar, suzgecten: !secili };
            if (is !== 'kesinlesme') govde.borclular = k.borclular;
            d.gt = await gtIstek('', govde);
            d.gtAcik = true;
            gtYokla();
        } catch (x) { bildir(x.message, 'hata'); }
        if (d.sekme === 'kesin') ksCiz();
    }
    // Kutu başlığının kapsam eki: seçim varsa seçili borçlular, yoksa süzgeçtekiler (1.12.2026).
    function ksKapsamEki() {
        if (d.ks.secim.size) return ' — seçili ' + sayi(d.ks.secim.size) + ' borçlu';
        const l = d.ks.liste;
        return l ? ' — süzgeçteki ' + sayi(l.toplam) + ' borçlu' : '';
    }
    function ksOnayKutusu(o) {
        if (o.is === 'mernis' || o.is === 'teblig') return ksMernisOnayi(o);
        const t = o.t, talep = o.is === 'talep';
        const satirlar = [];
        const bos_ = talep ? !t.borclu : !t.dosya;
        if (bos_) {
            satirlar.push(talep ? kapsamSoz(true) + ' ' + sayi(t.satir) + ' borçlunun hiçbiri kesinleştirilebilir değil (ya da talebi zaten gönderildi); talep gönderilmeyecek.'
                                : kapsamSoz(true) + ' borçluların hepsi UYAP\'ta kesinleşmiş ya da itiraz / durdurma var; UYAP\'a sorulacak dosya yok.');
        } else if (talep) {
            satirlar.push(kapsamSoz(true) + ' ' + sayi(t.borclu) + ' borçluya (' + sayi(t.dosya) + ' dosya) "Takibin Kesinleşmesi" talebi gönderilecek: ≈ '
                + sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.');
            satirlar.push('Her talep UYAP\'ta hazırlanır, takılı e-imza kartıyla imzalanır ve gönderilir; gönderilen talep geri alınamaz.');
            satirlar.push('Gönderimden hemen önce borçlunun UYAP\'ta zaten kesinleşmiş olup olmadığına bakılır; kesinleşmişse talep gönderilmez. Bugün talep gönderilmiş borçluya yeniden gönderilmez.');
        } else {
            satirlar.push(kapsamSoz(true) + ' ' + sayi(t.borclu) + ' borçlunun ' + sayi(t.dosya) + ' dosyasında kesinleşme durumu UYAP\'tan alınacak (sorgu hakkı harcanmaz, UYAP\'ta bir şey değişmez): ≈ '
                + sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.');
            satirlar.push('UYAP\'ta kesinleşmiş görünen borçluların İş Listesi\'ndeki kesinleştirme işleri otomatik tamamlanır.');
        }
        return e('div', { sinif: 'i-gt', role: 'region', 'aria-label': KS_ISLER[o.is] }, [
            e('div', { stil: 'font-weight:600;margin-bottom:6px', metin: KS_ISLER[o.is] + ksKapsamEki() }),
            e('div', {}, satirlar.map(function(m) { return e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: m }); })),
            !bos_ && mesaiMi() ? e('div', { sinif: 'i-gt-uyari', role: 'note',
                metin: MESAI_UYARISI }) : null,
            e('div', { sinif: 'i-eylem' }, bos_ ? [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Kapat', onclick: function() { d.ks.onay = null; ksCiz(); } })
            ] : [
                e('button', { sinif: 'i-d ana', type: 'button', metin: talep ? 'E-imzala ve gönder (' + sayi(t.borclu) + ' borçlu)' : 'Başlat (' + sayi(t.dosya) + ' dosya)',
                    onclick: function() { ksBaslat(o.is); } }),
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { d.ks.onay = null; ksCiz(); } })
            ])
        ]);
    }

    // Mernis sorgusu (salt okuma) ve yeniden tebliğ talebi (ÜCRETLİ: borçlu başına ≈ 265 TL, e-Barobirlik kartından).
    function ksMernisOnayi(o) {
        const t = o.t, teblig = o.is === 'teblig';
        const satirlar = [];
        const bos_ = !t.borclu;
        if (bos_) {
            satirlar.push(teblig
                ? 'Süzgeçte yeniden tebliğ talebine hazır borçlu yok: önce "Mernis adresini sorgula" ile ödeme emri iade dönen borçluların Mernis adresi alınmalı (elle incelenmesi gerekenler ve talebi gönderilmiş olanlar dahil edilmez).'
                : 'Süzgeçte ödeme emri iade dönmüş (ve yeniden tebliğ talebi gönderilmemiş) borçlu yok; UYAP\'a sorgu atılmayacak.');
        } else if (teblig) {
            satirlar.push(kapsamSoz(true) + ' ' + sayi(t.borclu) + ' borçluya (' + sayi(t.dosya) + ' dosya) yeniden tebliğ talebi gönderilecek: ' +
                sayi(t.uygun) + ' borçluya T.K. 21/2 şerhli, ' + sayi(t.farkli) + ' borçluya Mernis adresine normal tebligat.');
            satirlar.push('ÜCRETLİDİR: toplam ≈ ' + sayi(t.tutar) + ' TL e-Barobirlik kartından düşer. Gönderilen talep geri alınamaz.');
            satirlar.push('Her borçlu için göndermeden hemen önce dosyanın evraklarına bakılır; iade sonrası tebligat talebi evrakı varsa gönderilmez. ≈ ' +
                sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.');
        } else {
            satirlar.push('Süzgeçte ödeme emri iade dönmüş ' + sayi(t.borclu) + ' borçlunun (' + sayi(t.dosya) + ' dosya) Mernis adresi UYAP\'tan sorgulanacak ve borçluya giden ilk ödeme emri zarfının adresiyle karşılaştırılacak: ≈ ' +
                sayi(t.istek) + ' istek, ' + sureYazisi(t.sure_sn) + '.');
            satirlar.push('Kesin sonucu (21/2\'ye uygun ya da farklı adres) kayıtlı borçlu yeniden sorulmaz; dosya panelinden yeniden sorgulanabilir. Sonuç borçlunun dosyadaki kaydına yazılır; talep gönderilmez.');
        }
        if (!o.anladim) o.anladim = false;
        const onay = teblig && !bos_ ? e('label', { sinif: 'i-gt-uyari', stil: 'display:flex;gap:6px;align-items:flex-start;cursor:pointer' }, [
            e('input', { type: 'checkbox', checked: o.anladim, 'aria-label': 'Ücretli olduğunu anladım',
                onchange: function(ev) { o.anladim = ev.target.checked; ksCiz(); } }),
            'Talebin ücretli olduğunu ve geri alınamayacağını anladım.']) : null;
        return e('div', { sinif: 'i-gt', role: 'region', 'aria-label': KS_ISLER[o.is] }, [
            e('div', { stil: 'font-weight:600;margin-bottom:6px', metin: KS_ISLER[o.is] + ksKapsamEki() }),
            e('div', {}, satirlar.map(function(m) { return e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: m }); })),
            !bos_ && mesaiMi() ? e('div', { sinif: 'i-gt-uyari', role: 'note',
                metin: MESAI_UYARISI }) : null,
            onay,
            e('div', { sinif: 'i-eylem' }, bos_ ? [
                e('button', { sinif: 'i-d', type: 'button', metin: 'Kapat', onclick: function() { d.ks.onay = null; ksCiz(); } })
            ] : [
                e('button', { sinif: 'i-d ana', type: 'button', disabled: teblig && !o.anladim,
                    metin: teblig ? 'E-imzala ve gönder (' + sayi(t.borclu) + ' borçlu, ≈ ' + sayi(t.tutar) + ' TL)' : 'Başlat (' + sayi(t.borclu) + ' borçlu)',
                    onclick: function() { ksBaslat(o.is); } }),
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { d.ks.onay = null; ksCiz(); } })
            ])
        ]);
    }

    function ksCiz() {
        const odakVardi = !!(document.activeElement && document.activeElement.closest && document.activeElement.closest('.i-dlp'));
        const eskiAna = govde.querySelector('.i-ana');
        const imza = dlSorgusu();
        const yer = eskiAna && d.ks.cizimImzasi === imza ? eskiAna.scrollTop : 0;
        d.ks.cizimImzasi = imza;
        bos(govde);
        dlAcilirKaldir();
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const f = d.ks.filtre, l = d.ks.liste;
        const suruyor = gtSuruyor();
        const dugme = function(is, title, birincil) {
            return e('button', { sinif: 'i-d m-ek' + (birincil ? ' ana' : ''), type: 'button', metin: KS_KISA[is], 'aria-label': KS_ISLER[is],
                title: suruyor ? SUREN_IS_IPUCU : title, 'data-is': is, disabled: suruyor,
                'aria-pressed': d.ks.onay && d.ks.onay.is === is ? 'true' : null, onclick: function() { ksGuncelle(is); } });
        };
        const grup = function(ad, dugmeler) {
            return e('div', { sinif: 'i-is-grubu m-ek', role: 'group', 'aria-label': ad }, [e('span', { sinif: 'i-is-etiket', metin: ad + ':' })].concat(dugmeler));
        };
        ana.appendChild(e('div', { sinif: 'i-arac' }, [
            e('div', { sinif: 'i-dl-sayi', role: 'status' }, l ? [e('b', { metin: sayi(l.toplam) }), ' borçlu listeleniyor',
                l.genel_toplam !== l.toplam ? e('span', { sinif: 'alt', metin: ' · bu sekmede toplam ' + sayi(l.genel_toplam) + ' borçlu' }) : null] : []),
            e('div', { sinif: 'i-bosluk' }), mAracDugmesi(ana),
            grup('Kesinleşme', [
                dugme('kesinlesme', kapsamSoz(true) + ' dosyalarda takibin UYAP\'ta kesinleşip kesinleşmediği alınır (dosya başına 1 istek; sorgu hakkı harcanmaz, UYAP\'ta bir şey değişmez).'),
                dugme('talep', kapsamSoz(true) + ' kesinleştirilebilir borçlulara "Takibin Kesinleşmesi" talebi e-imzayla gönderilir; gönderilen talep geri alınamaz. Önce kaç borçlu olduğu gösterilir ve onayınız istenir.', true),
                e('button', { sinif: 'i-d m-ek i-ks-elle', type: 'button', metin: 'Kesinleşmiş say', disabled: !d.ks.secim.size,
                    title: 'Seçili borçluları "UYAP\'ta kesinleşmiş" diye işaretler (ör. mazbatayı UYAP\'ta elle bağlayıp kesinleştirdiyseniz). UYAP\'a istek atmaz; sonraki UYAP okuması bunu geri almaz. Önce satırları seçin.',
                    onclick: ksElleKesinlesti })]),
            grup('İade dönenler', [
                dugme('mernis', 'Ödeme emri iade dönen borçluların Mernis adresi sorgulanır ve ilk giden tebligatın adresiyle karşılaştırılır (talep gönderilmez).'),
                dugme('teblig', 'Mernis karşılaştırması yapılmış borçlulara yeniden tebliğ talebi: adres aynıysa T.K. 21/2 şerhli, farklıysa Mernis adresine normal tebligat. ÜCRETLİDİR, e-imzalıdır, geri alınamaz; tutar onay kutusunda gösterilir.')])
        ]));
        if (d.ks.onay) ana.appendChild(ksOnayKutusu(d.ks.onay));
        if (gtGorunsun()) ana.appendChild(gtPaneli());

        // Durum grupları: sayılar öteki süzgeçlere uyan borçlulardan; basınca yalnız o grup (yeniden basınca kaldırılır).
        const grupAdet = {};
        ((l && l.secenekler && l.secenekler.grup) || []).forEach(function(o) { grupAdet[o.deger] = o.adet; });
        const secGrup = f.grup || '';
        ana.appendChild(sifirKartGizle(e('div', { sinif: 'i-asamalar', role: 'group', 'aria-label': 'Durum grupları' }, ((l && l.gruplar) || []).map(function(g) {
            const on = secGrup === g.kod;
            return e('button', { sinif: 'i-asama' + (on ? ' on' : ''), type: 'button', title: g.etiket, 'aria-pressed': on ? 'true' : 'false',
                onclick: function() { dlUygula('grup', on ? '' : g.kod); } },
                [e('div', { sinif: 'n', metin: sayi(grupAdet[g.kod] || 0) }), e('div', { sinif: 't', metin: g.etiket }),
                 e('i', { stil: 'background:' + (KS_GRUP_RENK[g.kod] || '#8a877e') })]);
        }))));

        // Açılış tarihi, Süzgeçler penceresi
        const tarih = function(k, ad) {
            const t = e('input', { type: 'date', value: f[k], title: ad, 'aria-label': ad });
            t.addEventListener('change', function() { if (!tarihTamMi(t.value)) return; f[k] = t.value; f.sayfa = 1; yukle(); });
            return t;
        };
        const sira = dlSiraEsitle();
        const tarihSuzgecleri = dlTarihSuzgecleri();
        const suzgecSayisi = sira.length + tarihSuzgecleri.length;
        const herhangi = suzgecSayisi > 0;
        const ya = DL_YILAY.acilis_yil, ay = DL_YILAY.acilis_ay;
        const yaOzet = [f[ya.k] ? dlSuzgecOzeti(ya) : '', f[ay.k] ? dlSuzgecOzeti(ay) : ''].filter(Boolean).join(' · ');
        ana.appendChild(e('div', { sinif: 'i-dl-suzgec m-ek', role: 'group', 'aria-label': 'Süzgeçler' }, [
            e('div', { sinif: 'i-dl-alan' }, [e('span', { metin: 'Açılış tarihi' }), e('div', { sinif: 'i-dl-tarih' }, [
                tarih('acilis_bas', 'Açılış tarihi: başlangıç'), '–', tarih('acilis_son', 'Açılış tarihi: bitiş'),
                e('button', { type: 'button', sinif: 'i-d i-dl-yilay' + (yaOzet ? ' dolu' : ''), 'data-dl': 'acilis_ya', 'aria-haspopup': 'dialog',
                    'aria-expanded': d.ks.acik === 'acilis_ya' ? 'true' : 'false', title: 'Açılış yılına ve ayına göre süz',
                    onclick: function() { dlAc('acilis_ya'); } }, [e('span', { metin: yaOzet || 'Yıl / ay' }), huni()])])]),
            e('div', { sinif: 'i-dl-suzgec-sag' }, [
                e('button', { type: 'button', sinif: 'i-d' + (herhangi ? ' dolu' : ''), 'data-dl': 'suzgecler', 'aria-haspopup': 'dialog',
                    'aria-expanded': d.ks.acik === 'suzgecler' ? 'true' : 'false', title: 'Konan süzgeçler: kaldırın ya da sürükleyerek sırasını değiştirin',
                    onclick: function() { dlAc('suzgecler'); } }, [huni(), e('span', { metin: 'Süzgeçler' + (suzgecSayisi ? ' (' + suzgecSayisi + ')' : '') })]),
                herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', stil: 'padding:6px 0', metin: 'Süzgeçleri kaldır', onclick: dlTumunuTemizle }) : null
            ])
        ]));
        if (herhangi) {
            const etiketler = tarihSuzgecleri.map(function(t) { return { ad: t.ad, metin: t.metin, kaldir: function() { t.kaldir(); f.sayfa = 1; yukle(); } }; })
                .concat(sira.map(function(k) {
                    const c = KS_SUZGECLER.find(function(x) { return x.k === k; });
                    return { ad: c.ad, metin: dlSuzgecOzeti(c), kaldir: function() { dlSuzgecKaldir(k); } };
                }));
            ana.appendChild(e('div', { sinif: 'i-secili i-dl-secili' }, [e('span', { metin: 'Süzgeç:' })].concat(etiketler.map(function(x) {
                return e('span', { sinif: 'et' }, [
                    e('button', { type: 'button', sinif: 'et-ad', title: 'Süzgeçleri göster (sırası ve kaldırma)', onclick: function() { dlAc('suzgecler'); } },
                        [e('span', { metin: x.ad + ':' }), e('b', { metin: x.metin })]),
                    e('button', { type: 'button', sinif: 'et-x', metin: '✕', title: x.ad + ' süzgecini kaldır', 'aria-label': x.ad + ' süzgecini kaldır', onclick: x.kaldir })
                ]);
            }))));
        }
        ana.appendChild(ekranIpucu([
            'Ödeme emri tebliğ edilen borçlular burada kesinleşir. Kartlardan "Kesinleştirilebilir"e tıklayın, sonra "Talep gönder…".',
            'Yalnız alacaklı vekili olduğunuz İcra Dosyası türündeki açık dosyalar; talimat, iflas, MTS ve ihtiyati haciz dosyaları bu listede yok.',
            'Tebliğ ve mazbata bilgisi 1. adımdaki Tebligatlar sekmesinde "Tebligatları UYAP\'tan al…" ile ya da dosya panelinden alınır.'
        ], [
            l && l.rol_bilinmiyor ? 'Tarafımız bilinmeyen ' + sayi(l.rol_bilinmiyor) + ' borçlu listede yok (dosyanın tarafları henüz alınmamış): Dosya Listesi\'nde "UYAP\'tan al: Eksik taraflar".' : null,
            l && l.avukat_bilinmiyor ? 'E-imza avukatının adı henüz kayıtlı değil; program UYAP\'a e-imzayla bir sonraki girişte kaydeder.' : null
        ]));

        // Tablo
        const ksSutun = gorunenSutunlar(KS_SUTUN, l);
        const basliklar = ksSutun.map(function(c) {
            const id = c.k || c.s;
            const dolu = !!(c.k && f[c.k]) || (id === 'dosya_no' && !!f.yil) || (id === 'acilis' && !!(f.acilis_bas || f.acilis_son || f.acilis_yil || f.acilis_ay));
            const ok = f.sirala === c.s ? (f.yon === 'azalan' ? '↓' : '↑') : '';
            return e('th', {}, [e('button', { type: 'button', sinif: dolu ? 'dolu' : '', 'data-dl': id,
                'aria-expanded': d.ks.acik === id ? 'true' : 'false', 'aria-haspopup': 'dialog', title: c.ad + ': süzmek ya da sıralamak için tıklayın',
                onclick: function() { dlAc(c); } },
                [e('span', { metin: c.ad }), ok ? e('span', { sinif: 'ok', metin: ok }) : null, dolu ? e('span', { sinif: 'nokta', title: 'Süzgeç var' }) : null, huni()])]);
        });
        const tablo = e('table', { sinif: 'dl' }, [e('thead', {}, [e('tr', {}, basliklar)])]);
        const silik = function(m, t) { return e('span', { sinif: 'silik', metin: m, title: t }); };
        const saat = function(z) { return z ? gunMetni(z.slice(0, 10)) + ' ' + z.slice(11, 16) : ''; };
        const hucre = function(c, s) {
            switch (c.k || c.s) {
                case 'birim': return e('td', { sinif: 'tek', title: s.birim }, [ikiSatir(s.birim, 0)]);
                case 'dosya_no': return e('td', { sinif: 'say' }, [e('span', { sinif: 'dno', metin: s.dosya_no })]);
                case 'alacakli': return e('td', { sinif: 'tek', title: s.alacaklilar.join('\n') },
                    s.alacaklilar.length ? [ikiSatir(s.alacaklilar[0], s.alacaklilar.length - 1)] : [silik('—')]);
                case 'borclu': return e('td', { sinif: 'tek', title: s.borclu }, [ikiSatir(s.borclu, 0)]);
                case 'takip_yolu': return e('td', { sinif: 'tek', title: s.takip_turu + (s.takip_yolu ? ' › ' + s.takip_yolu : '') }, [s.takip_yolu || silik('—', 'Takip türü UYAP\'tan henüz alınmadı')]);
                case 'asama': return e('td', {}, [s.asama ? chip(s.asama, s.asama_tarihi) : silik('—', 'Takip aşaması henüz hesaplanmadı')]);
                case 'mazbata': return e('td', { sinif: 'tek', title: s.barkod ? 'Barkod ' + s.barkod : '' },
                    [s.mazbata === 'donmedi' || !s.mazbata ? silik(s.mazbata_etiket) : s.mazbata_etiket]);
                case 'kesinlesme': {
                    if (!s.kesinlesme_tarihi) return e('td', {}, [silik(s.kesinlesme_etiket || '—', 'Kesinleşme günü hesaplanamadı (tebliğ tarihi ya da mazbata yok)')]);
                    return e('td', { sinif: 'say', title: s.kesinlesme_etiket + (s.elle_tarih ? ' (gün elle girildi)' : '') }, [gunMetni(s.kesinlesme_tarihi),
                        s.kalan_gun != null ? e('div', { sinif: 'alt', metin: s.kalan_gun + ' gün kaldı' }) : s.teblig_bekleniyor ? e('div', { sinif: 'alt', metin: 'Tebliğ bekleniyor' }) : null,
                        s.elle_tarih ? e('div', { sinif: 'alt', metin: 'elle girildi' }) : null]);
                }
                case 'grup': return e('td', { title: s.fiili === 'sorgu' ? 'Bu borçluya kesinleşme isteyen bir UYAP sorgusu yapılmış: UYAP takibi kesinleşmiş saymış.'
                        : s.fiili === 'haciz' ? 'Dosyada haciz kabulü, haciz yazısı ya da haciz cevabı var (tek borçlu): takip kesinleşmiş.' : null },
                    [e('span', { sinif: 'chip', stil: '--r:' + (KS_GRUP_RENK[s.grup] || '#8a877e'), metin: s.grup_etiket })]);
                case 'uyap': {
                    if (s.uyap === true) return e('td', { title: 'UYAP\'tan alındı: ' + saat(s.uyap_zamani) }, ['Kesinleşti', s.uyap_gunu ? e('div', { sinif: 'alt', metin: 'görüldü ' + gunMetni(s.uyap_gunu) }) : null]);
                    if (s.uyap === false) return e('td', { title: 'UYAP\'tan alındı: ' + saat(s.uyap_zamani) }, [silik('Kesinleşmedi'), e('div', { sinif: 'alt', metin: saat(s.uyap_zamani) })]);
                    return e('td', {}, [silik('—', 'Kesinleşme durumu UYAP\'tan henüz alınmadı')]);
                }
                case 'talep': {
                    if (!s.talep) return e('td', {}, [silik('—', 'Kesinleştirme talebi gönderilmedi')]);
                    return e('td', { sinif: 'tek', title: s.talep.mesaj || s.talep.etiket }, [s.talep.sonuc === 'hata' ? e('span', { stil: 'color:#b84444', metin: s.talep.etiket }) : s.talep.etiket,
                        e('div', { sinif: 'alt', metin: saat(s.talep.zaman) })]);
                }
                case 'yeniden': {
                    if (!s.yeniden) return e('td', {}, [silik('—', 'Ödeme emri iade dönmemiş')]);
                    const m = s.mernis;
                    const ipucu = [m ? 'Mernis: ' + (m.adres || '(alınamadı)') : '', m ? 'İlk tebligat: ' + (m.teblig_adresi || '(okunamadı)') : '',
                        m && m.aciklama ? m.aciklama : '', s.yeniden_talep && s.yeniden_talep.mesaj ? 'Talep: ' + s.yeniden_talep.mesaj : ''].filter(Boolean).join('\n');
                    const renk = { uygun: 'var(--i-vurgu)', farkli: '#3f7fa3', hata: '#b84444', elle: '#a15c00' }[s.yeniden];
                    return e('td', { sinif: 'tek', title: ipucu }, [s.yeniden === 'sorgulanmadi' ? silik(s.yeniden_etiket) : e('span', { stil: renk ? 'color:' + renk : '', metin: s.yeniden_etiket }),
                        s.yeniden_talep ? e('div', { sinif: 'alt', metin: saat(s.yeniden_talep.zaman) }) : (m && m.zaman ? e('div', { sinif: 'alt', metin: 'Mernis ' + saat(m.zaman) }) : null)]);
                }
                case 'acilis': return e('td', { sinif: 'say' }, [s.acilis_tarihi ? gunMetni(s.acilis_tarihi) : silik('—')]);
            }
            return e('td', {});
        };
        tablo.tHead.rows[0].insertBefore(sayfaSecimBasligi('i-ks-sec', 'Bu sayfadaki borçluları seç'), tablo.tHead.rows[0].firstChild);
        if (!l || !l.satirlar.length) {
            tablo.appendChild(e('tbody', {}, [e('tr', {}, [e('td', { colspan: String(ksSutun.length + 1), sinif: 'silik', stil: 'text-align:center;padding:26px' },
                [l ? 'Bu süzgece uyan borçlu yok. ' : 'Yükleniyor…',
                 l && herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', onclick: dlTumunuTemizle }) : null])])]));
        } else {
            l.satirlar.forEach(function(s) {
                const tr = hucreEtiketle(e('tr', {}, ksSutun.map(function(c) { return c.avukat ? avukatHucresi(s.avukatlar, l) : hucre(c, s); })), ksSutun);
                tr.insertBefore(secimHucresi(d.ks.secim.has(s.bag), 'Borçluyu seç: ' + s.borclu + ' (' + s.dosya_no + ')',
                    function(v) { if (v) d.ks.secim.add(s.bag); else d.ks.secim.delete(s.bag); ksSecimYaz(); }, 'i-ks-sec', { 'data-bag': String(s.bag) }), tr.firstChild);
                tablo.appendChild(e('tbody', { sinif: 'tik' + (d.secili && d.secili.id === s.dosya ? ' sec' : ''), onclick: function() { dosyaAc(s.dosya); } }, [tr]));
            });
        }
        ana.appendChild(satirSecimCubugu(l ? l.toplam : 0, 'borçlu', async function() {
            (await istek('kesinlestirme_kimlikleri?' + dlSorgusu(true) + '&is=hepsi')).borclular.forEach(function(x) { d.ks.secim.add(x); });
            ksSecimYaz();
        }, function() { d.ks.secim.clear(); ksSecimYaz(); }));
        ana.appendChild(tabloKutusu(tablo, 'kesin'));
        if (l && l.toplam > l.boyut) {
            const son = Math.max(1, Math.ceil(l.toplam / l.boyut));
            const git = function(n) { return function() { f.sayfa = n; yukle(); }; };
            ana.appendChild(e('div', { sinif: 'i-sayfa' }, [
                e('span', { metin: ((l.sayfa - 1) * l.boyut + 1) + '–' + Math.min(l.toplam, l.sayfa * l.boyut) + ' / ' + l.toplam + ' borçlu gösteriliyor' }),
                e('span', {}, [
                    e('button', { sinif: 'i-d kucuk', metin: '‹ Önceki', disabled: l.sayfa <= 1, onclick: git(l.sayfa - 1) }), ' ', l.sayfa + ' / ' + son, ' ',
                    e('button', { sinif: 'i-d kucuk', metin: 'Sonraki ›', disabled: l.sayfa >= son, onclick: git(l.sayfa + 1) })
                ])
            ]));
        }
        if (d.secili) panelCiz();
        let kendiKaydirma = false;
        if (yer > 0) { kendiKaydirma = true; ana.scrollTop = yer; setTimeout(function() { kendiKaydirma = false; }, 200); }
        ana.addEventListener('scroll', function() { if (kendiKaydirma) { kendiKaydirma = false; return; } if (d.ks.acik) dlKapat(); });
        if (d.ks.acik) dlAcilirCiz(odakVardi);
    }

    // ── Sorgu (28.11.2026; plan Desktop\süreçler\sorgu haciz satış sekmeleri.md) ──
    // Borçlu başına satır (src/icra_sorgu_liste.rs): alacaklı vekili olduğumuz açık icra dosyalarında takibi kesinleşmiş
    // aktif borçlular; sütunlar sorgu türleri (o borçlunun O DOSYADAKİ son sorgusu). Sekme UYAP'a istek atmaz. İpotek /
    // rehin takipleri, MTS, talimat ve iflas dosyaları yok; daire kümeleri (Genel / Abonelik / Banka) üstteki düğmelerle
    // ayrılır. Üstte durum grupları (adetli; basınca süzer). Süzgeç pencereleri Dosya Listesi ile ortak (D()).
    // Toplu sorgu: "Sorgula…" süzgeçteki (ya da seçili) borçluların sorgularını tahminle gösterip sıraya alır; "Sıra"
    // bekleyenleri gösterir ve "Devam et" ile sürdürür (src/icra_sorgu_sira.rs). Tek dosya sorgusu dosya kartında.
    const SG_TUR = [['banka', 'Banka', 'Banka (hesabı olan bankalar)'], ['arac', 'Araç', 'Araç (EGM)'], ['tapu', 'Tapu', 'Tapu (TAKBİS)'],
                    ['sgk', 'SGK', 'SGK (alt sorgular)'], ['sgk_haciz', 'SGK Haciz', 'SGK Haciz'], ['posta_ceki', 'Posta Çeki', 'Posta çeki'],
                    ['firma', 'Firma', 'Firma (ortaklık / temsil; yalnız kişi borçlu)'], ['icra_dosyasi', 'İcra Dos.', 'İcra Dosyası (alacaklı olduğu dosyalar)']];
    const SG_SUTUN = [
        { ad: 'İcra Dairesi', k: 'birim', s: 'birim' },
        { ad: 'Dosya No', k: 'dosya_no', s: 'dosya_no' },
        { ad: 'Alacaklı', k: 'alacakli', s: 'alacakli' },
        { ad: 'Borçlu', k: 'borclu', s: 'borclu' },
        { ad: 'Avukat', k: 'avukat', s: 'avukat', kodlu: true, avukat: true },
        { ad: 'Durum', k: 'grup', s: 'grup', kodlu: true }
    ].concat(SG_TUR.map(function(t) { return { ad: t[1], k: t[0], s: t[0], kodlu: true, tur: true, uzun: t[2] }; })).concat([
        { ad: 'Son Sorgu', s: 'son', tarih: true, not: 'Borçlunun bu dosyadaki en yeni sorgusunun gününe göre sıralayın.' },
        { ad: 'Hak', s: 'hak', sayisal: true, not: 'Dosyanın bugün kalan ücretsiz sorgu hakkına göre sıralayın (bugün sorgu yapılmadıysa bilinmez; tam hak varsayılır).' }
    ]);
    const SG_KUME = { ad: 'Daire kümesi', k: 'kume', kodlu: true };
    const SG_SUZGECLER = SG_SUTUN.filter(function(c) { return c.k; }).concat([SG_KUME, DL_YIL, DL_YILAY.acilis_yil, DL_YILAY.acilis_ay]);
    function sgFiltreBos() {
        const f = { acilis_bas: '', acilis_son: '', sirala: '', yon: 'artan', sayfa: 1, sira: [] };
        SG_SUZGECLER.forEach(function(c) { f[c.k] = ''; });
        return f;
    }
    // secim: seçili borçlular (bağ kimlikleri; sayfalar arasında korunur). plan: açık "Sorgula…" kutusu. sira: açık "Sıra" kutusu.
    // alt: etkin alt sekme ('' = Tümü, yoksa tür kodu). sekmeler: alt sekme çubuğundaki sayılar (son gelen).
    d.sg = { filtre: sgFiltreBos(), liste: null, acik: null, yazi: '', cizimImzasi: '', sutun: SG_SUTUN, suzgecler: SG_SUZGECLER, bos: sgFiltreBos,
             secim: new Set(), plan: null, planSec: null, sira: null, alt: '', sekmeler: null };
    d.sgt = {};
    // Durum grubu → temanın durum rengi (tema.css --cu-d-<ton>, -zemin, -yazi).
    const SG_TON = { sorgulanmadi: 'notr', eksik: 'bilgi', sirada: 'mor', var: 'iyi', yok: 'notr', eski: 'uyari', engel: 'kritik',
        // 29.11.2026: belirsiz = iş kesinleşmeyi UYAP'ta denetler; öteki üçüne istek atılmaz (görünür, sorgulanmaz)
        belirsiz: 'bilgi', kesinlesmemis: 'uyari', durmus: 'kritik', pasif: 'notr' };

    // ── Toplu sorgu sırası ──
    // Öncelik sırası sunucudan gelir (liste.oncelik); bu yedektir.
    const SG_ONCELIK = ['sgk', 'arac', 'tapu', 'banka', 'sgk_haciz', 'posta_ceki', 'firma', 'icra_dosyasi'];
    // Plan kutusundaki ad ve açıklama.
    const SG_PLAN = { sgk: ['SGK', 'alt sorgular aşağıda seçilir; ücretsiz hak harcamaz'], arac: ['Araç', 'EGM; mahrumiyet, otopark ve plaka ile'],
                      tapu: ['Tapu', 'TAKBİS; hisse ve takyidat ile'], banka: ['Banka', 'hesabı olan bankalar'], sgk_haciz: ['SGK Haciz', 'SGK haciz kayıtları'],
                      posta_ceki: ['Posta Çeki', 'PTT posta çeki hesabı'], firma: ['Firma', 'ortaklık ve temsil; yalnız kişi borçluda'],
                      icra_dosyasi: ['İcra Dosyası', 'alacaklı olduğu dosyalar; kurum borçluda dosya kartından'] };
    // Plan ve sıraya alma isteğinin gövdesi: süzgeç (listedeki sıralamayla), türler, seçim.
    // Tür alt sekmesinde kapsam o listenin süzgecindeki borçlulardır ve yalnız o tür sorulur.
    function sgIstekGovdesi() {
        const p = d.sg.plan, suzgec = {};
        new URLSearchParams(dlSorgusu(true)).forEach(function(v, k) { suzgec[k] = v; });
        // SGK alt sorguları (13.12.2026): seçim yapılmadıysa sunucu kayıtlı seçimi kullanır.
        const sgkAlt = p.sgkAlt ? Array.from(p.sgkAlt) : undefined;
        if (d.sg.alt) return { alt: d.sg.alt, suzgec: suzgec, eksik: p.eksik, kesinlesme_denetle: !!p.denetle, sgk_alt: sgkAlt };
        return { suzgec: suzgec, turler: Array.from(p.turler), eksik: p.eksik, secim: Array.from(d.sg.secim), kesinlesme_denetle: !!p.denetle, sgk_alt: sgkAlt };
    }
    // Tahmin: kaç sorgu, kaçı bugün, kaç istek, ne kadar süre (UYAP'a istek atmaz).
    async function sgPlanHesapla() {
        const p = d.sg.plan;
        if (!p) return;
        const n = ++p.sayac;
        p.hata = '';
        if (!d.sg.alt && !p.turler.size) { p.t = null; p.hata = 'En az bir sorgu türü seçin.'; sgCiz(); return; }
        if (p.sgkAlt && !p.sgkAlt.size && (d.sg.alt === 'sgk' || (!d.sg.alt && p.turler.has('sgk')))) { p.t = null; p.hata = 'SGK için en az bir alt sorgu seçin.'; sgCiz(); return; }
        const govdeP = sgIstekGovdesi();
        p.imza = JSON.stringify(govdeP);             // tahminin hangi kapsam için yapıldığı (sgPlanTazele)
        try {
            const t = await istek('sorgu_plani', govdeP);
            if (d.sg.plan !== p || p.sayac !== n) return;
            p.t = t;
            if (!p.sgkAlt && Array.isArray(t.sgk_alt_secili)) p.sgkAlt = new Set(t.sgk_alt_secili);
            if (!p.sgkAltlari && Array.isArray(t.sgk_altlari)) p.sgkAltlari = t.sgk_altlari;
        } catch (x) {
            if (d.sg.plan !== p || p.sayac !== n) return;
            p.t = null; p.hata = x.message;
        }
        if (d.sekme === 'sorgu') sgCiz();
    }
    // Plan açıkken süzgeç, seçim ya da alt sekme değişirse kutu eski kapsamın tahminini gösterir ama "Sıraya al" yeni
    // kapsamla giderdi (onaylanandan çok sorgu sıraya girebilirdi). Kapsam değişince tahmin yeniden hesaplanır; o sırada
    // kutu "Hesaplanıyor…" der ve düğmeler kapalıdır.
    function sgPlanTazele() {
        const p = d.sg.plan;
        if (!p || p.gonderiliyor || !p.imza || (!d.sg.alt && !p.turler.size)) return;
        if (p.imza === JSON.stringify(sgIstekGovdesi())) return;
        p.t = null;
        sgPlanHesapla();
    }
    function sgPlanAc() {
        if (d.sg.plan) { d.sg.plan = null; sgCiz(); return; }
        const l = d.sg.liste;
        if (!d.sg.planSec) d.sg.planSec = { turler: null, eksik: true, denetle: true };
        // "Tümü"de tür seçimi oturum boyunca hatırlanır; ilk açılışta Ayarlar'daki standart küme. Liste henüz gelmediyse
        // (ya da alınamadıysa) yedek küme yalnız bu kutu içindir; kalıcı seçim liste gelince kurulur.
        let turler = d.sg.planSec.turler;
        if (!d.sg.alt && !turler) {
            const standart = ((l && l.turler) || []).filter(function(t) { return t.standart; }).map(function(t) { return t.kod; });
            turler = new Set(standart.length ? standart : SG_ONCELIK);
            if (l && l.turler) d.sg.planSec.turler = turler;
        }
        d.sg.sira = null;
        d.sg.plan = { turler: d.sg.alt ? new Set([d.sg.alt]) : turler, eksik: d.sg.planSec.eksik, denetle: !!d.sg.planSec.denetle, t: null, hata: '', sayac: 0, gonderiliyor: false,
                      sgkAlt: d.sg.planSec.sgkAlt || null, sgkAltlari: null };
        sgCiz();
        sgPlanHesapla();
    }
    // Sıradaki sorguları başlatır (toplu tarama motoru; ilerleme üstteki panelde). dosyalar: yalnız bu dosyaların
    // sıradaki kalemleri ("Sorgula…" kutusunun kapsamı); verilmezse bütün sıra ("Sıra → Devam et").
    async function sgSiraBaslat(dosyalar) {
        if (!Array.isArray(dosyalar)) dosyalar = null;
        else if (!dosyalar.length) { bildir('Bugün yapılabilecek sorgu yok: bu dosyaların bugünkü ücretsiz hakkı bitti.'); await yukle(); return; }
        d.sg.sira = null;
        if (gtSuruyor()) {
            d.gtAcik = true;
            bildir('Süren bir toplu iş var; bitince Sıra → “Devam et” ile başlatın.');
        } else {
            try {
                d.gt = await gtIstek('', dosyalar ? { mod: 'sorgu', dosyalar: dosyalar } : { mod: 'sorgu' });
                d.gtAcik = true;
                if (d.gt && d.gt.mod !== 'sorgu') bildir('Başka bir toplu iş sürüyor; bitince Sıra → “Devam et” ile başlatın.');
                gtYokla();
            } catch (x) { bildir(x.message, 'hata'); }
        }
        await yukle();
    }
    async function sgSirayaAl(baslat) {
        const p = d.sg.plan;
        if (!p || p.gonderiliyor) return;
        p.gonderiliyor = true;
        sgCiz();
        try {
            const v = await istek('sorgu_sirala', sgIstekGovdesi());
            d.sg.plan = null;
            d.sg.secim.clear();
            bildir(sayi(v.eklenen) + ' sorgu sıraya alındı.');
            if (baslat) await sgSiraBaslat(v.baslat_dosyalar); else await yukle();   // eski sunucu listeyi vermez → bütün sıra
        } catch (x) {
            p.gonderiliyor = false; p.hata = x.message;
            if (d.sekme === 'sorgu') sgCiz();
        }
    }
    async function sgSiraAc() {
        if (d.sg.sira) { d.sg.sira = null; sgCiz(); return; }
        try { d.sg.sira = { o: await istek('sorgu_sirasi'), onay: false }; }
        catch (x) { bildir(x.message, 'hata'); return; }
        d.sg.plan = null;
        if (d.sekme === 'sorgu') sgCiz();
    }
    async function sgSiraBosalt() {
        try {
            const v = await istek('sorgu_sira_bosalt', {});
            bildir(sayi(v.cikarilan) + ' sorgu sıradan çıkarıldı.');
        } catch (x) { bildir(x.message, 'hata'); }
        d.sg.sira = null;
        yukle();
    }
    const sgMesaiUyarisi = function() {
        return mesaiMi() ? e('div', { sinif: 'i-gt-uyari', role: 'note',
            metin: MESAI_UYARISI }) : null;
    };
    function sgPlanKutusu() {
        const alt = d.sg.alt, altAdi = alt ? (SG_PLAN[alt] || [alt, ''])[0] : '';
        const p = d.sg.plan, l = D().liste, t = p.t, n = alt ? 0 : d.sg.secim.size, suruyor = gtSuruyor();
        const b = function(x) { return e('b', { metin: x }); };
        const turKutusu = function(k, i) {
            const kutu = e('input', { type: 'checkbox', checked: p.turler.has(k) });
            kutu.addEventListener('change', function() { if (kutu.checked) p.turler.add(k); else p.turler.delete(k); sgPlanHesapla(); });
            const adet = t && (t.turler || []).find(function(x) { return x.kod === k; });
            const ad = SG_PLAN[k] || [k, ''];
            return e('label', {}, [kutu, e('span', {}, [(i + 1) + '. ' + ad[0], adet ? e('b', { title: 'Bu türde sıraya alınacak sorgu', metin: ' · ' + sayi(adet.adet) }) : null,
                e('small', { metin: ad[1] })])]);
        };
        // SGK alt sorguları: her biri dosya başına ayrı istek; kurum borçluda yalnız iş yeri yapılır.
        const sgkAltKutusu = function() {
            if (!p.sgkAltlari || !p.sgkAlt) return null;
            return e('div', { sinif: 'sg-sgk-alt', role: 'group', 'aria-label': 'SGK alt sorguları' }, [e('small', { stil: 'flex-basis:100%;color:var(--i-soluk)',
                metin: 'SGK alt sorguları (her biri dosya başına ayrı istek; kurum borçluda yalnız iş yeri):' })].concat(p.sgkAltlari.map(function(a) {
                const k = e('input', { type: 'checkbox', checked: p.sgkAlt.has(a.kod) });
                k.addEventListener('change', function() {
                    if (k.checked) p.sgkAlt.add(a.kod); else p.sgkAlt.delete(a.kod);
                    d.sg.planSec.sgkAlt = p.sgkAlt;
                    sgPlanHesapla();
                });
                return e('label', {}, [k, e('span', { metin: a.ad })]);
            })));
        };
        const eksik = e('input', { type: 'checkbox', checked: p.eksik });
        eksik.addEventListener('change', function() { p.eksik = d.sg.planSec.eksik = eksik.checked; sgPlanHesapla(); });
        const tazelik = (t && t.tazelik_gun) || (l && l.tazelik_gun) || 30;
        const satirlar = [];
        if (p.hata) satirlar.push(e('div', { sinif: 'i-gt-uyari', role: 'alert', metin: p.hata }));
        else if (!t) satirlar.push(e('div', { sinif: 'i-gt-not', metin: 'Hesaplanıyor…' }));
        else if (!t.sorgu && t.sira_bugun) {
            // 02.12.2026: eksik kalemler zaten sıradaysa kutu "yeni sorgu yok" deyip düğmeleri kapatıyordu.
            satirlar.push(e('div', {}, [b(sayi(t.sira_bugun) + ' sorgu'), ' bu dosyalarda zaten sırada; bugün yapılabilir.'
                + (t.sira_sonra ? ' ' + sayi(t.sira_sonra) + ' sorgu günlük hak dolduğu için sonraki günlere kalır.' : '')]));
            satirlar.push(e('div', {}, ['UYAP yükü (bugün): yaklaşık ', b(sayi(t.istek) + ' istek'), ', ' + sureYazisi(t.sure_sn) + ' (istekler arası 3–4 sn).']));
        }
        else if (!t.sorgu && t.sira_sonra) satirlar.push(e('div', {}, [b(sayi(t.sira_sonra) + ' sorgu zaten sırada'),
            ' ama bu dosyaların bugünkü ücretsiz hakkı bitti; yarın Sıra → “Devam et” ile yapılır.']));
        else if (!t.sorgu) satirlar.push(e('div', {}, [b('Sıraya alınacak yeni sorgu yok.'),
            (t.kesinlesmemis || 0) + (t.durmus || 0) + (t.pasif || 0) + (t.denetlenebilir || 0) >= t.satir && t.satir > 0
                ? ' Bu borçlulara istek atılmaz (aşağıda nedenleri).'
                : ' Seçilen türlerin hepsi taze, zaten sırada ya da bu borçlularda yapılamıyor.']));
        else {
            satirlar.push(e('div', {}, [b(sayi(t.sorgu) + ' sorgu'), ' sıraya alınacak: ' + sayi(t.borclu) + ' borçlu, ' + sayi(t.dosya) + ' dosya.']));
            satirlar.push(e('div', {}, t.sonra
                ? ['Bugün ', b(sayi(t.bugun)), ' sorgu yapılabilir; ', b(sayi(t.sonra)), ' sorgu günlük hak dolduğu için sonraki günlere kalır (dosya başına günde '
                    + t.ucretsiz_hak + ' ücretsiz hak). Hepsi en erken ' + t.gun + ' günde biter.']
                : ['Hepsi bugünkü ücretsiz hakka sığıyor.']));
            satirlar.push(e('div', {}, ['UYAP yükü (bugün): yaklaşık ', b(sayi(t.istek) + ' istek'), ', ' + sureYazisi(t.sure_sn) + ' (istekler arası 3–4 sn)'
                + (t.sira_bugun ? '; sırada bekleyen ' + sayi(t.sira_bugun) + ' sorgu dahil.' : '.')]));
        }
        if (t) {
            const atlanan = [];
            if (t.taze) atlanan.push(sayi(t.taze) + ' sorgu taze (' + (p.eksik ? 'son ' + tazelik + ' gün' : 'bugün sorgulandı') + ')');
            if (t.sirada) atlanan.push(sayi(t.sirada) + ' sorgu zaten sırada');
            if (t.il_gerekli) atlanan.push(sayi(t.il_gerekli) + ' kurum borçluda İcra Dosyası (il gerekir; dosya kartından sorgulanır)');
            if (atlanan.length) satirlar.push(e('div', { sinif: 'i-gt-not', metin: 'Atlanan: ' + atlanan.join(' · ') + '.' }));
            // Kesinleşmesi belirsiz borçlular (29.11.2026): iş, dosyayı UYAP'tan alırken kesinleşmeyi kendiliğinden denetler.
            if (t.denetlenecek) satirlar.push(e('div', { sinif: 'i-gt-not sg-denetlenecek', metin: sayi(t.denetlenecek)
                + ' borçlunun kesinleşmesi belirsiz: iş, dosyayı UYAP\'tan alırken kesinleşmeyi orada denetler (dosya başına 1 istek). Kesinleşmişse Kesinleştirme sekmesindeki değer de güncellenir ve sorgu yapılır; değilse başka istek atılmaz.' }));
            // İstek atılmayan borçlular: listede görünürler, sorgulanmazlar.
            const yok = [];
            if (t.kesinlesmemis) yok.push('kesinleşmediği bilinen ' + sayi(t.kesinlesmemis) + ' borçlu');
            if (t.durmus) yok.push('itirazlı / durdurulmuş ' + sayi(t.durmus) + ' borçlu');
            if (t.pasif) yok.push('pasif / beklemede ' + sayi(t.pasif) + ' borçlu');
            if (t.denetlenebilir) yok.push('kesinleşmesi belirsiz ' + sayi(t.denetlenebilir) + ' borçlu (denetim kapalı)');
            if (yok.length) satirlar.push(e('div', { sinif: 'i-gt-not sg-istek-yok', metin: 'İstek atılmayacak: ' + yok.join(' · ') + '. Listede görünmeyi sürdürürler.' }));
        }
        // Denetim varsayılan açıktır; kapatılırsa kesinleşmesi belirsiz borçlulara hiç istek atılmaz.
        let denetleSatiri = null;
        if (t && (t.denetlenebilir || t.denetlenecek)) {
            const dk = e('input', { type: 'checkbox', checked: !!p.denetle, 'data-secenek': 'kesinlesme_denetle' });
            dk.addEventListener('change', function() { p.denetle = d.sg.planSec.denetle = dk.checked; sgPlanHesapla(); });
            denetleSatiri = e('label', { sinif: 'sg-secenek' }, [dk, e('span', {}, ['Kesinleşmesi belirsiz borçluları da al (' + sayi(t.denetlenebilir + t.denetlenecek) + ' borçlu)',
                e('small', { metin: 'Kesinleştiği bilinmeyen ama olabilecek borçlular. İş kesinleşmeyi UYAP\'ta denetler (dosya başına 1 istek). Kapatırsanız yalnız kesinleştiği bilinenler sorgulanır.' })])]);
        }
        const var_ = !!(t && t.sorgu) && !p.gonderiliyor;
        const yalnizSira = !!(t && !t.sorgu && t.sira_bugun && Array.isArray(t.baslat_dosyalar)) && !p.gonderiliyor;
        const oncelik = (l && l.oncelik) || SG_ONCELIK;
        return e('div', { sinif: 'sg-kutu', role: 'region', 'aria-label': 'Toplu sorgu planı' }, [
            e('div', { stil: 'font-weight:600', metin: (alt ? altAdi + ' sorgula — ' : 'Sorgula — ')
                + (n ? 'seçili ' + sayi(t && t.satir != null ? t.satir : n) + ' borçlu' + (t && t.satir != null && t.satir < n ? ' (seçtiğiniz ' + sayi(n) + ' borçludan süzgeçte olanlar)' : '')
                     : 'süzgeçteki ' + sayi(t ? t.satir : (l ? (alt ? l.borclu_sayisi : l.toplam) : 0)) + ' borçlu') }),
            alt ? e('div', { sinif: 'sg-tek-tur', stil: 'margin:8px 0' }, ['Bu alt sekmede yalnız ', b(altAdi), ' sorgulanır (' + (SG_PLAN[alt] || [alt, ''])[1] + '). Öteki türler için “Tümü” alt sekmesini kullanın.'])
                : e('div', { sinif: 'sg-turler', role: 'group', 'aria-label': 'Sorgu türleri (öncelik sırasıyla)' }, oncelik.reduce(function(a, k, i) {
                    a.push(turKutusu(k, i));
                    if (k === 'sgk' && p.turler.has('sgk')) a.push(sgkAltKutusu());
                    return a;
                }, [])),
            alt === 'sgk' ? e('div', { sinif: 'sg-turler' }, [sgkAltKutusu()]) : null,
            e('label', { sinif: 'sg-secenek' }, [eksik, e('span', {}, ['Yalnız eksik ve eskiyen sorgular',
                e('small', { metin: 'Son ' + tazelik + ' gün içinde sonucu olan tür yeniden sorulmaz. Kapatırsanız yalnız bugün sorgulananlar atlanır.' })])]),
            denetleSatiri,
            e('div', { sinif: 'sg-tahmin', role: 'status' }, satirlar),
            e('div', { sinif: 'i-gt-not', metin: (alt ? '' : 'Numara öncelik sırasıdır: hak harcamayan ve en çok işe yarayan sorgular önce yapılır. ')
                + 'Her dosya ayrı sorgulanır. Hak biten dosya durur, kalan sorgular sırada bekler; ücretli sorguya hiç girilmez.' }),
            var_ || yalnizSira ? sgMesaiUyarisi() : null,
            e('div', { sinif: 'i-eylem' }, [
                yalnizSira
                    ? e('button', { sinif: 'i-d ana', type: 'button', disabled: suruyor, metin: 'Sıradakileri başlat (' + sayi(t.sira_bugun) + ' sorgu)',
                        title: suruyor ? 'Süren bir toplu iş var; bitince başlatın.' : 'Yalnız bu dosyaların sırada bekleyen sorgularını UYAP\'ta yapar',
                        onclick: function() { const ds = t.baslat_dosyalar || []; d.sg.plan = null; d.sg.secim.clear(); sgSiraBaslat(ds); } })
                    : e('button', { sinif: 'i-d ana', type: 'button', disabled: !var_ || suruyor, metin: 'Sıraya al ve başlat' + (t && t.sorgu ? ' (' + sayi(t.sorgu) + ' sorgu)' : ''),
                        title: suruyor ? 'Süren bir toplu iş var; “Yalnız sıraya al” ile ekleyip sonra başlatabilirsiniz.' : 'Sorguları sıraya yazar ve bu dosyalarda UYAP\'ta yapmaya başlar',
                        onclick: function() { sgSirayaAl(true); } }),
                e('button', { sinif: 'i-d', type: 'button', disabled: !var_, metin: 'Yalnız sıraya al',
                    title: 'Sorgular sıraya yazılır; UYAP\'a istek atılmaz. Sonra Sıra → “Devam et” ile başlatılır.', onclick: function() { sgSirayaAl(false); } }),
                e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { d.sg.plan = null; sgCiz(); } })
            ])
        ]);
    }
    function sgSiraKutusu() {
        const x = d.sg.sira, o = x.o, suruyor = gtSuruyor();
        const b = function(m) { return e('b', { metin: m }); };
        const satirlar = [];
        if (!o.bekleyen) satirlar.push(e('div', { metin: 'Sırada bekleyen sorgu yok.' }));
        else {
            satirlar.push(e('div', {}, o.bugun
                ? [b(sayi(o.bugun) + ' sorgu'), ' bugün yapılabilir (' + sayi(o.dosya_bugun) + ' dosya): yaklaşık ' + sayi(o.istek) + ' istek, ' + sureYazisi(o.sure_sn) + '.']
                : ['Bugün yapılabilecek sorgu yok: sıradaki dosyaların bugünkü ücretsiz hakkı doldu.']));
            if (o.sonra) satirlar.push(e('div', {}, [b(sayi(o.sonra) + ' sorgu'), ' günlük hak dolduğu için sonraki günlere kalıyor'
                + (o.hak_bekleyen_dosya ? ' (' + sayi(o.hak_bekleyen_dosya) + ' dosyanın bugünkü hakkı bitti)' : '') + '. Hepsi en erken ' + o.gun + ' günde biter.']));
            satirlar.push(e('div', { sinif: 'i-gt-not', metin: 'Bekleyenler: ' + (o.turler || []).map(function(t) { return t.ad + ' ' + sayi(t.adet); }).join(' · ') }));
        }
        if (o.bugun_yapilan || o.bugun_atlanan || o.bugun_hata) {
            satirlar.push(e('div', { sinif: 'i-gt-not', metin: 'Bugünkü sonuç: ' + sayi(o.bugun_yapilan) + ' sorgu yapıldı'
                + (o.bugun_atlanan ? ', ' + sayi(o.bugun_atlanan) + ' atlandı' : '') + (o.bugun_hata ? ', ' + sayi(o.bugun_hata) + ' hata' : '') + '.' }));
        }
        const nedenler = (o.nedenler || []).length ? e('details', {}, [e('summary', { metin: 'Atlanan ve hatalı sorguların nedenleri' }),
            e('ul', { sinif: 'i-gt-uyarilar' }, o.nedenler.map(function(m) { return e('li', { metin: (m.durum === 'hata' ? 'Hata' : 'Atlandı') + ': ' + m.neden + ' (' + sayi(m.adet) + ')' }); }))]) : null;
        const dugmeler = x.onay ? [
            e('span', { metin: sayi(o.bekleyen) + ' sorgu sıradan çıkarılacak (yapılmış sorgular silinmez).' }),
            e('button', { sinif: 'i-d tehlike', type: 'button', metin: 'Evet, sırayı boşalt', onclick: sgSiraBosalt }),
            e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: function() { x.onay = false; sgCiz(); } })
        ] : [
            e('button', { sinif: 'i-d ana', type: 'button', disabled: !o.bugun || suruyor, metin: 'Devam et' + (o.bugun ? ' (' + sayi(o.bugun) + ' sorgu)' : ''),
                title: suruyor ? 'Süren bir toplu iş var; bitince başlatın.' : 'Sıradaki sorguları UYAP\'ta yapmaya başlar', onclick: sgSiraBaslat }),
            o.bekleyen ? e('button', { sinif: 'i-d', type: 'button', metin: 'Sırayı boşalt', disabled: suruyor, onclick: function() { x.onay = true; sgCiz(); } }) : null,
            e('button', { sinif: 'i-d', type: 'button', metin: 'Kapat', onclick: function() { d.sg.sira = null; sgCiz(); } })
        ];
        return e('div', { sinif: 'sg-kutu', role: 'region', 'aria-label': 'Sorgu sırası' }, [
            e('div', { stil: 'font-weight:600', metin: 'Sorgu sırası — ' + (o.bekleyen ? sayi(o.bekleyen) + ' sorgu bekliyor (' + sayi(o.bekleyen_dosya) + ' dosya)' : 'boş') }),
            e('div', { sinif: 'sg-tahmin', role: 'status' }, satirlar),
            nedenler,
            e('div', { sinif: 'i-gt-not', metin: 'Sıra veritabanında tutulur; program kapanıp açılsa da kaybolmaz. Bugün hakkı bittiği bilinen dosyaya istek atılmaz; ücretli sorguya hiç girilmez.' }),
            o.bugun && !x.onay ? sgMesaiUyarisi() : null,
            e('div', { sinif: 'i-eylem' }, dugmeler)
        ]);
    }
    // Sıra çalışırken liste sessizce yenilenir (en çok 10 sn'de bir; açık kutu ya da odak varken beklenir).
    let sgCanliIz = '', sgCanliSon = 0, sgCanliSuruyor = false;
    async function sgCanliYenile(t) {
        if (t.mod !== 'sorgu' || d.sekme !== 'sorgu' || !govde || sgCanliSuruyor || t.captcha || D().acik || d.sg.plan || d.sg.sira) return;
        const iz = String(t.i);
        if (iz === sgCanliIz || Date.now() - sgCanliSon < CANLI_ARA_MS) return;
        const odak = document.activeElement;
        if (odak && kok && kok.contains(odak) && /^(INPUT|SELECT|TEXTAREA)$/.test(odak.tagName)) return;
        sgCanliSuruyor = true;
        try {
            const alt = d.sg.alt, st = D(), sorgu = dlSorgusu();
            const liste = await istek(alt ? 'sorgu_tur_listesi?tur=' + alt + '&' + sorgu : 'sorgu_listesi?' + sorgu);
            if (!govde || d.sekme !== 'sorgu' || d.sg.alt !== alt || D().acik || d.sg.plan || d.sg.sira || dlSorgusu() !== sorgu) return;
            st.liste = liste;
            if (liste && liste.sekmeler) d.sg.sekmeler = liste.sekmeler;
            sgCanliIz = iz;
            aktifCiz();
        } catch (x) {
            // sessiz: bir sonraki yoklamada yeniden denenir
        } finally {
            sgCanliSon = Date.now(); sgCanliSuruyor = false;
        }
    }

    // ── Sorgu alt sekmeleri: "Tümü" (borçlu başına) + tür başına kayıt listesi (src/icra_sorgu_tur.rs) ──
    // Tür listesinde bulunan her kayıt bir satırdır (banka, araç, hisse, işveren …); satırlar dosya başına gruplanır.
    // Ortak sütunlar sabittir; türe özgü sütunlar sunucudan gelir (liste.sutunlar) ve ilk yanıtta duruma işlenir.
    const SGT_ORTAK = [
        { ad: 'İcra Dairesi', k: 'birim', s: 'birim' },
        { ad: 'Dosya No', k: 'dosya_no', s: 'dosya_no' },
        { ad: 'Alacaklı', k: 'alacakli', s: 'alacakli' },
        { ad: 'Borçlu', k: 'borclu', s: 'borclu' },
        { ad: 'Avukat', k: 'avukat', s: 'avukat', kodlu: true, avukat: true }
    ];
    // Sorgu: tazeliğe göre süzülür (yas), sorgu gününe göre sıralanır.
    const SGT_DURUM = [{ ad: 'Durum', k: 'grup', s: 'grup', kodlu: true }];
    const SGT_SON = [{ ad: 'Sorgu', k: 'yas', s: 'sorgu', kodlu: true, tarih: true }];
    const SGT_TON = { var: 'iyi', yok: 'notr', sorgulanmadi: 'notr', engel: 'kritik' };
    function sgtDurum(tur) {
        if (!d.sgt[tur]) {
            const st = { tur: tur, liste: null, acik: null, yazi: '', cizimImzasi: '', turSutun: null };
            st.sutun = SGT_ORTAK.concat(SGT_DURUM, SGT_SON);
            st.suzgecler = st.sutun.concat([SG_KUME, DL_YIL, DL_YILAY.acilis_yil, DL_YILAY.acilis_ay]);
            st.bos = function() {
                const f = { acilis_bas: '', acilis_son: '', sirala: '', yon: 'artan', sayfa: 1, sira: [] };
                st.suzgecler.forEach(function(c) { f[c.k] = ''; });
                return f;
            };
            st.filtre = st.bos();
            // Açılışta yalnız kaydı bulunan satırlar; süzgeç kaldırılınca kayıtsız borçlular da görünür.
            st.filtre.grup = 'var';
            d.sgt[tur] = st;
        }
        return d.sgt[tur];
    }
    function sgtSutunlariKur(st, l) {
        if (st.turSutun || !l || !l.sutunlar) return;
        st.turSutun = l.sutunlar.map(function(c, i) {
            return { ad: c.ad, k: c.k, s: c.k, kodlu: c.kodlu, tarih: c.tarih, sayisal: c.sayi && !c.tarih, sayi: c.sayi, genis: c.genis, alan: i };
        });
        st.sutun = SGT_ORTAK.concat(SGT_DURUM, st.turSutun, SGT_SON);
        st.suzgecler = st.sutun.concat([SG_KUME, DL_YIL, DL_YILAY.acilis_yil, DL_YILAY.acilis_ay]);
        st.suzgecler.forEach(function(c) { if (st.filtre[c.k] === undefined) st.filtre[c.k] = ''; });
    }
    function sgAltSec(kod) {
        dlKapat();
        d.sg.alt = kod;
        d.sg.plan = null;
        d.sg.sira = null;
        sgCiz();
        yukle();
    }
    // Alt sekme çubuğu: Tümü + türler (tablodaki sırayla); sayı, o türde kaydı bulunan borçlu.
    function sgAltCubugu() {
        const sayilar = {};
        (d.sg.sekmeler || []).forEach(function(x) { sayilar[x.kod] = x.var; });
        const dugme = function(kod, ad, ipucu) {
            const on = (d.sg.alt || '') === kod;
            return e('button', { sinif: 'i-d kucuk' + (on ? ' on' : ''), type: 'button', role: 'tab', 'aria-selected': on ? 'true' : 'false', 'data-alt': kod || 'tumu', title: ipucu,
                onclick: function() { if (!on) sgAltSec(kod); } },
                [e('span', { metin: ad }), kod && sayilar[kod] != null ? e('small', { metin: sayi(sayilar[kod]) }) : null]);
        };
        return e('div', { sinif: 'sg-alt', role: 'tablist', 'aria-label': 'Sorgu türü' },
            [dugme('', 'Tümü', 'Bütün sorgular tek tabloda: borçlu başına satır')].concat(SG_TUR.map(function(t) {
                const ad = (SG_PLAN[t[0]] || [t[1]])[0];
                return dugme(t[0], ad, ad + ': bulunan her kayıt bir satır' + (sayilar[t[0]] != null ? ' · kaydı bulunan ' + sayi(sayilar[t[0]]) + ' borçlu' : ''));
            })));
    }
    // Açılış tarihi, "Süzgeçler" penceresi ve konan süzgeçlerin etiketleri (etkin liste: D()). Süzgeç varsa true.
    function sgSuzgecBolumu(ana) {
        const st = D(), f = st.filtre;
        const tarih = function(k, ad) {
            const t = e('input', { type: 'date', value: f[k], title: ad, 'aria-label': ad });
            t.addEventListener('change', function() { if (!tarihTamMi(t.value)) return; f[k] = t.value; f.sayfa = 1; yukle(); });
            return t;
        };
        const sira = dlSiraEsitle();
        const tarihSuzgecleri = dlTarihSuzgecleri();
        const suzgecSayisi = sira.length + tarihSuzgecleri.length;
        const herhangi = suzgecSayisi > 0;
        const ya = DL_YILAY.acilis_yil, ay = DL_YILAY.acilis_ay;
        const yaOzet = [f[ya.k] ? dlSuzgecOzeti(ya) : '', f[ay.k] ? dlSuzgecOzeti(ay) : ''].filter(Boolean).join(' · ');
        ana.appendChild(e('div', { sinif: 'i-dl-suzgec m-ek', role: 'group', 'aria-label': 'Süzgeçler' }, [
            e('div', { sinif: 'i-dl-alan' }, [e('span', { metin: 'Açılış tarihi' }), e('div', { sinif: 'i-dl-tarih' }, [
                tarih('acilis_bas', 'Açılış tarihi: başlangıç'), '–', tarih('acilis_son', 'Açılış tarihi: bitiş'),
                e('button', { type: 'button', sinif: 'i-d i-dl-yilay' + (yaOzet ? ' dolu' : ''), 'data-dl': 'acilis_ya', 'aria-haspopup': 'dialog',
                    'aria-expanded': st.acik === 'acilis_ya' ? 'true' : 'false', title: 'Açılış yılına ve ayına göre süz',
                    onclick: function() { dlAc('acilis_ya'); } }, [e('span', { metin: yaOzet || 'Yıl / ay' }), huni()])])]),
            e('div', { sinif: 'i-dl-suzgec-sag' }, [
                e('button', { type: 'button', sinif: 'i-d' + (herhangi ? ' dolu' : ''), 'data-dl': 'suzgecler', 'aria-haspopup': 'dialog',
                    'aria-expanded': st.acik === 'suzgecler' ? 'true' : 'false', title: 'Konan süzgeçler: kaldırın ya da sürükleyerek sırasını değiştirin',
                    onclick: function() { dlAc('suzgecler'); } }, [huni(), e('span', { metin: 'Süzgeçler' + (suzgecSayisi ? ' (' + suzgecSayisi + ')' : '') })]),
                herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', stil: 'padding:6px 0', metin: 'Süzgeçleri kaldır', onclick: dlTumunuTemizle }) : null
            ])
        ]));
        if (herhangi) {
            const etiketler = tarihSuzgecleri.map(function(t) { return { ad: t.ad, metin: t.metin, kaldir: function() { t.kaldir(); f.sayfa = 1; yukle(); } }; })
                .concat(sira.map(function(k) {
                    const c = st.suzgecler.find(function(x) { return x.k === k; });
                    return { ad: c.ad, metin: dlSuzgecOzeti(c), kaldir: function() { dlSuzgecKaldir(k); } };
                }));
            ana.appendChild(e('div', { sinif: 'i-secili i-dl-secili' }, [e('span', { metin: 'Süzgeç:' })].concat(etiketler.map(function(x) {
                return e('span', { sinif: 'et' }, [
                    e('button', { type: 'button', sinif: 'et-ad', title: 'Süzgeçleri göster (sırası ve kaldırma)', onclick: function() { dlAc('suzgecler'); } },
                        [e('span', { metin: x.ad + ':' }), e('b', { metin: x.metin })]),
                    e('button', { type: 'button', sinif: 'et-x', metin: '✕', title: x.ad + ' süzgecini kaldır', 'aria-label': x.ad + ' süzgecini kaldır', onclick: x.kaldir })
                ]);
            }))));
        }
        return herhangi;
    }
    function sgtCiz() {
        const st = sgtDurum(d.sg.alt);
        const odakVardi = !!(document.activeElement && document.activeElement.closest && document.activeElement.closest('.i-dlp'));
        const eskiAna = govde.querySelector('.i-ana');
        const imza = st.tur + '?' + dlSorgusu();
        const yer = eskiAna && st.cizimImzasi === imza ? eskiAna.scrollTop : 0;
        st.cizimImzasi = imza;
        bos(govde);
        dlAcilirKaldir();
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const f = st.filtre, l = st.liste;
        const turAdi = (SG_PLAN[st.tur] || [st.tur])[0];
        const adetler = function(k) { const m = {}; ((l && l.secenekler && l.secenekler[k]) || []).forEach(function(o) { m[o.deger] = o.adet; }); return m; };
        ana.appendChild(sgAltCubugu());

        const kumeAdet = adetler('kume');
        const kumeDugme = function(kod, ad) {
            const on = (f.kume || '') === kod;
            return e('button', { sinif: 'i-d kucuk' + (on ? ' on' : ''), type: 'button', 'aria-pressed': on ? 'true' : 'false',
                metin: ad + (kod && l ? ' (' + sayi(kumeAdet[kod] || 0) + ')' : ''), onclick: function() { if (!on) dlUygula('kume', kod); } });
        };
        const siraSayisi = (l && l.sira_bekleyen) || 0;
        ana.appendChild(e('div', { sinif: 'i-arac' }, [
            e('div', { sinif: 'i-dl-sayi', role: 'status' }, l ? [e('b', { metin: sayi(l.toplam) }), ' satır · ' + sayi(l.borclu_sayisi) + ' borçlu, ' + sayi(l.dosya_sayisi) + ' dosya'] : []),
            e('div', { sinif: 'i-bosluk' }), mAracDugmesi(ana),
            e('div', { sinif: 'sg-kume m-ek', role: 'group', 'aria-label': 'Daire kümesi' },
                [e('span', { metin: 'Daire' }), kumeDugme('', 'Tümü')].concat(((l && l.kumeler) || []).map(function(k) { return kumeDugme(k.kod, k.etiket); }))),
            e('div', { sinif: 'sg-eylem m-ek' }, [
                siraSayisi || d.sg.sira ? e('button', { sinif: 'i-d sg-sira-dugme', type: 'button', metin: 'Sıra (' + sayi(siraSayisi) + ')', 'aria-pressed': d.sg.sira ? 'true' : 'false',
                    title: 'Sırada bekleyen sorgular: bugün yapılabilecekler, sonraya kalanlar, “Devam et”', onclick: sgSiraAc }) : null,
                e('button', { sinif: 'i-d ana sg-sorgula', type: 'button', metin: turAdi + ' sorgula…', 'aria-pressed': d.sg.plan ? 'true' : 'false',
                    title: 'Süzgeçteki borçluların ' + turAdi + ' sorgusunu planlar: önce kaç sorgu, kaç istek ve ne kadar süre olduğu gösterilir', onclick: sgPlanAc })
            ])
        ]));
        if (d.sg.plan) ana.appendChild(sgPlanKutusu());
        if (d.sg.sira) ana.appendChild(sgSiraKutusu());
        if (gtGorunsun()) ana.appendChild(gtPaneli());

        // Kartlar: dört durum (basınca yalnız o durum) + "Sorgu eskidi" (seçili durumun içinde eskiyenleri süzer).
        const grupAdet = adetler('grup'), yasAdet = adetler('yas');
        const kart = function(on, n, ad, renk, ipucu, tikla) {
            return e('button', { sinif: 'i-asama' + (on ? ' on' : ''), type: 'button', title: ipucu, 'aria-pressed': on ? 'true' : 'false', onclick: tikla },
                [e('div', { sinif: 'n', metin: sayi(n) }), e('div', { sinif: 't', metin: ad }), e('i', { stil: 'background:var(--cu-d-' + renk + ')' })]);
        };
        const kartlar = ((l && l.gruplar) || []).map(function(g) {
            const on = (f.grup || '') === g.kod;
            return kart(on, grupAdet[g.kod] || 0, g.etiket, SGT_TON[g.kod] || 'notr', g.etiket, function() { dlUygula('grup', on ? '' : g.kod); });
        });
        if (l) {
            const eskiOn = f.yas === 'eski';
            kartlar.push(kart(eskiOn, yasAdet.eski || 0, 'Sorgu eskidi', 'uyari', 'Görünen durumun içinde, sorgusu ' + l.tazelik_gun + ' günden eski olanlar',
                function() { dlUygula('yas', eskiOn ? '' : 'eski'); }));
        }
        ana.appendChild(sifirKartGizle(e('div', { sinif: 'i-asamalar', role: 'group', 'aria-label': 'Durum grupları' }, kartlar)));
        const herhangi = sgSuzgecBolumu(ana);
        ana.appendChild(ekranIpucu([
            e('span', { metin: 'Bulunan her kayıt bir satırdır; satırlar dosya başına gruplanır. Kaydı olmayan borçlular öteki kartlardadır. Bu liste UYAP\'a istek atmaz; “'
                + turAdi + ' sorgula…” yalnız bu türü sorgular.' }),
            l ? e('span', { metin: 'Sorgu ' + l.tazelik_gun + ' günden eskiyse “eskidi” işareti alır; bulduğu kayıtlar listede kalır.'
                + (st.tur === 'arac' || st.tur === 'tapu' ? ' Haciz bilgisi sorgu günündeki ' + (st.tur === 'arac' ? 'mahrumiyet' : 'takyidat')
                    + ' kayıtlarındandır; “haciz konursa sıra” önde geçerli kamu / icra / ihtiyati hacizleri ve ' + (st.tur === 'arac' ? 'rehinleri' : 'ipotekleri') + ' sayar.' : '') }) : null
        ]));

        // Tablo
        const gSutun = gorunenSutunlar(st.sutun, l);
        const basliklar = gSutun.map(function(c) {
            const id = c.k || c.s;
            const dolu = !!(c.k && f[c.k]) || (id === 'dosya_no' && !!f.yil);
            const ok = f.sirala === c.s ? (f.yon === 'azalan' ? '↓' : '↑') : '';
            return e('th', {}, [e('button', { type: 'button', sinif: dolu ? 'dolu' : '', 'data-dl': id,
                'aria-expanded': st.acik === id ? 'true' : 'false', 'aria-haspopup': 'dialog', title: c.ad + ': süzmek ya da sıralamak için tıklayın',
                onclick: function() { dlAc(c); } },
                [e('span', { metin: c.ad }), ok ? e('span', { sinif: 'ok', metin: ok }) : null, dolu ? e('span', { sinif: 'nokta', title: 'Süzgeç var' }) : null, huni()])]);
        });
        const tablo = e('table', { sinif: 'dl sgt sgt-tur' }, [e('thead', {}, [e('tr', {}, basliklar)])]);
        const silik = function(m, t) { return e('span', { sinif: 'silik', metin: m, title: t }); };
        // ilk: dosyanın ilk satırı; borcluIlk: borçlunun ilk satırı (yinelenen dosya / borçlu hücreleri soluk).
        const hucre = function(c, s, ilk, borcluIlk) {
            if (c.alan != null) {
                const a = (s.alan || [])[c.alan], m = a && a.m;
                if (!m) return e('td', { sinif: c.sayi ? 'say' : '', title: (a && a.ek) || '' }, [silik('—')]);
                return e('td', { sinif: (c.sayi ? 'say' : c.genis ? 'genis' : 'tek') + (c.alan === 0 ? ' ana-kayit' : ''), title: m + (a.ek ? '\n' + a.ek : '') }, [m]);
            }
            switch (c.k) {
                case 'birim': return e('td', { sinif: 'tek' + (ilk ? '' : ' tekrar'), title: s.birim, metin: s.birim });
                case 'dosya_no': return e('td', { sinif: 'say' + (ilk ? '' : ' tekrar') }, [e('span', { sinif: 'dno', metin: s.dosya_no })]);
                case 'alacakli': return e('td', { sinif: 'tek' + (ilk ? '' : ' tekrar'), title: s.alacaklilar.join('\n') },
                    s.alacaklilar.length ? [ikiSatir(s.alacaklilar[0], s.alacaklilar.length - 1)] : [silik('—')]);
                case 'borclu': return e('td', { sinif: 'tek' + (borcluIlk ? '' : ' tekrar'), title: s.borclu }, [s.borclu]);
                case 'yas': {
                    const siraNot = s.sirada ? 'Sorgu sırasında bekliyor' + (s.sira_neden ? ' (' + s.sira_neden + ')' : '') : '';
                    if (s.gun == null) {
                        return e('td', { sinif: 'say', title: siraNot || 'Sorgulanmadı' }, [s.sirada ? e('span', { sinif: 'sg-h sira', metin: 'sırada' }) : silik('—')]);
                    }
                    return e('td', { sinif: 'say', title: (s.gun === 0 ? 'Bugün sorgulandı' : s.gun + ' gün önce sorgulandı') + ' (' + s.zaman + ')' + (siraNot ? ' · ' + siraNot : '') }, [
                        s.gun === 0 ? 'bugün' : s.gun + ' gün önce',
                        s.eski ? e('span', { sinif: 'sg-yas', title: 'Sorgu eskidi', metin: 'eskidi' }) : null,
                        s.sirada ? e('span', { sinif: 'sg-sira', metin: 'sırada' }) : null]);
                }
                case 'grup': {
                    const ton = SGT_TON[s.grup] || 'notr';
                    return e('td', { title: s.hata ? 'Sorgulanamadı: ' + s.hata : '' },
                        [e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-' + ton + '-zemin);color:var(--cu-d-' + ton + '-yazi)', metin: s.grup_etiket })]);
                }
            }
            return e('td', {});
        };
        if (!l || !l.satirlar.length) {
            tablo.appendChild(e('tbody', {}, [e('tr', {}, [e('td', { colspan: String(gSutun.length), sinif: 'silik', stil: 'text-align:center;padding:26px' },
                [l ? 'Bu süzgece uyan kayıt yok. ' : 'Yükleniyor…',
                 l && herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', onclick: dlTumunuTemizle }) : null])])]));
        } else {
            // Ardışık aynı dosyanın satırları bir grup (tbody).
            let grup = null, onceki = null, oncekiBag = null;
            l.satirlar.forEach(function(s) {
                const ilk = s.dosya !== onceki;
                if (ilk) {
                    grup = e('tbody', { sinif: 'tik sgt-dosya' + (d.secili && d.secili.id === s.dosya ? ' sec' : ''),
                        onclick: (function(id) { return function() { dosyaAc(id); }; })(s.dosya) });
                    tablo.appendChild(grup);
                }
                const borcluIlk = ilk || s.bag !== oncekiBag;
                onceki = s.dosya; oncekiBag = s.bag;
                grup.appendChild(hucreEtiketle(e('tr', { sinif: ilk ? '' : 'ek' }, gSutun.map(function(c) { return c.avukat ? avukatHucresi(s.avukatlar, l) : hucre(c, s, ilk, borcluIlk); })), gSutun));
            });
        }
        ana.appendChild(tabloKutusu(tablo, 'sorgu-' + st.tur));
        if (l && l.toplam > l.boyut) {
            const son = Math.max(1, Math.ceil(l.toplam / l.boyut));
            const git = function(n) { return function() { f.sayfa = n; yukle(); }; };
            ana.appendChild(e('div', { sinif: 'i-sayfa' }, [
                e('span', { metin: ((l.sayfa - 1) * l.boyut + 1) + '–' + Math.min(l.toplam, l.sayfa * l.boyut) + ' / ' + l.toplam + ' satır gösteriliyor' }),
                e('span', {}, [
                    e('button', { sinif: 'i-d kucuk', metin: '‹ Önceki', disabled: l.sayfa <= 1, onclick: git(l.sayfa - 1) }), ' ', l.sayfa + ' / ' + son, ' ',
                    e('button', { sinif: 'i-d kucuk', metin: 'Sonraki ›', disabled: l.sayfa >= son, onclick: git(l.sayfa + 1) })
                ])
            ]));
        }
        if (d.secili) panelCiz();
        let kendiKaydirma = false;
        if (yer > 0) { kendiKaydirma = true; ana.scrollTop = yer; setTimeout(function() { kendiKaydirma = false; }, 200); }
        ana.addEventListener('scroll', function() { if (kendiKaydirma) { kendiKaydirma = false; return; } if (st.acik) dlKapat(); });
        if (st.acik) dlAcilirCiz(odakVardi);
    }

    function sgCiz() {
        sgPlanTazele();
        if (d.sg.alt) { sgtCiz(); return; }
        const odakVardi = !!(document.activeElement && document.activeElement.closest && document.activeElement.closest('.i-dlp'));
        const eskiAna = govde.querySelector('.i-ana');
        const imza = dlSorgusu();
        const yer = eskiAna && d.sg.cizimImzasi === imza ? eskiAna.scrollTop : 0;
        d.sg.cizimImzasi = imza;
        bos(govde);
        dlAcilirKaldir();
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const f = d.sg.filtre, l = d.sg.liste;
        ana.appendChild(sgAltCubugu());
        const adetler = function(k) { const m = {}; ((l && l.secenekler && l.secenekler[k]) || []).forEach(function(o) { m[o.deger] = o.adet; }); return m; };
        const ton = function(kod, parca) { return 'var(--cu-d-' + (SG_TON[kod] || 'notr') + (parca ? '-' + parca : '') + ')'; };

        // Sayı ve daire kümeleri (Genel / Abonelik / Banka ayrı çalışılır; kullanıcı kararı 28.11.2026).
        const kumeAdet = adetler('kume');
        const kumeDugme = function(kod, ad) {
            const on = (f.kume || '') === kod;
            return e('button', { sinif: 'i-d kucuk' + (on ? ' on' : ''), type: 'button', 'aria-pressed': on ? 'true' : 'false',
                metin: ad + (kod && l ? ' (' + sayi(kumeAdet[kod] || 0) + ')' : ''), onclick: function() { if (!on) dlUygula('kume', kod); } });
        };
        const secili = d.sg.secim.size;
        const siraSayisi = (l && l.sira_bekleyen) || 0;
        ana.appendChild(e('div', { sinif: 'i-arac' }, [
            e('div', { sinif: 'i-dl-sayi', role: 'status' }, l ? [e('b', { metin: sayi(l.toplam) }), ' borçlu, ' + sayi(l.dosya_sayisi) + ' dosya listeleniyor',
                l.genel_toplam !== l.toplam ? e('span', { sinif: 'alt', metin: ' · bu sekmede toplam ' + sayi(l.genel_toplam) + ' borçlu' }) : null,
                secili ? e('span', { sinif: 'alt', metin: ' · ' + sayi(secili) + ' seçili ' }) : null,
                secili ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'seçimi kaldır', onclick: function() { d.sg.secim.clear(); if (d.sg.plan) { sgCiz(); sgPlanHesapla(); } else sgCiz(); } }) : null] : []),
            e('div', { sinif: 'i-bosluk' }), mAracDugmesi(ana),
            e('div', { sinif: 'sg-kume m-ek', role: 'group', 'aria-label': 'Daire kümesi' },
                [e('span', { metin: 'Daire' }), kumeDugme('', 'Tümü')].concat(((l && l.kumeler) || []).map(function(k) { return kumeDugme(k.kod, k.etiket); }))),
            e('div', { sinif: 'sg-eylem m-ek' }, [
                siraSayisi || d.sg.sira ? e('button', { sinif: 'i-d sg-sira-dugme', type: 'button', metin: 'Sıra (' + sayi(siraSayisi) + ')', 'aria-pressed': d.sg.sira ? 'true' : 'false',
                    title: 'Sırada bekleyen sorgular: bugün yapılabilecekler, sonraya kalanlar, “Devam et”', onclick: sgSiraAc }) : null,
                e('button', { sinif: 'i-d ana sg-sorgula', type: 'button', metin: 'Sorgula…', 'aria-pressed': d.sg.plan ? 'true' : 'false',
                    title: (secili ? 'Seçili borçluların' : 'Süzgeçteki borçluların') + ' sorgularını planlar: önce kaç sorgu, kaç istek ve ne kadar süre olduğu gösterilir',
                    onclick: sgPlanAc })
            ])
        ]));
        if (d.sg.plan) ana.appendChild(sgPlanKutusu());
        if (d.sg.sira) ana.appendChild(sgSiraKutusu());
        if (gtGorunsun()) ana.appendChild(gtPaneli());

        // Durum grupları: sayılar öteki süzgeçlere uyan borçlulardan; basınca yalnız o grup (yeniden basınca kaldırılır).
        const grupAdet = adetler('grup');
        const secGrup = f.grup || '';
        ana.appendChild(sifirKartGizle(e('div', { sinif: 'i-asamalar', role: 'group', 'aria-label': 'Durum grupları' }, ((l && l.gruplar) || []).map(function(g) {
            const on = secGrup === g.kod;
            return e('button', { sinif: 'i-asama' + (on ? ' on' : ''), type: 'button', title: g.etiket, 'aria-pressed': on ? 'true' : 'false',
                onclick: function() { dlUygula('grup', on ? '' : g.kod); } },
                [e('div', { sinif: 'n', metin: sayi(grupAdet[g.kod] || 0) }), e('div', { sinif: 't', metin: g.etiket }), e('i', { stil: 'background:' + ton(g.kod) })]);
        }))));

        const herhangi = sgSuzgecBolumu(ana);
        const disi = (l && l.disi) || {};
        ana.appendChild(ekranIpucu([
            'Kesinleşen borçluların varlık sorguları. Borçluları seçip "Sorgula…"ya basın; kutu kaç sorgu yapılacağını gösterir, sonra sorgular sıraya alınır.',
            // `disi.belirsiz` yeni programda gelir (29.11.2026): orada BÜTÜN borçlular listede görünür; kesinleşmesi belirsiz
            // olanda iş kesinleşmeyi UYAP'ta denetler, kesinleşmediği bilinen / itirazlı / durdurulmuş / pasif olana istek
            // atılmaz. Eski programda liste yalnız kesinleşmiş borçlulardır.
            e('span', { metin: disi.belirsiz != null
                ? 'Alacaklı vekili olduğunuz açık icra dosyalarının bütün borçluları; her dosya ayrı sorgulanır. Kesinleşmesi belirsiz borçluda sorgu önce kesinleşmeyi UYAP\'ta denetler. Kesinleşmediği bilinen, itirazlı / durdurulmuş ve pasif borçlular görünür ama onlara istek atılmaz. İpotek / rehin takipleri, MTS, talimat ve iflas dosyaları bu listede yok. Liste kayıtlı sonuçları gösterir; UYAP\'a yalnız "Sorgula…" ile gidilir.'
                : 'Alacaklı vekili olduğunuz açık icra dosyalarında takibi kesinleşmiş aktif borçlular; her dosya ayrı sorgulanır. İpotek / rehin takipleri, MTS, talimat ve iflas dosyaları bu listede yok. Liste kayıtlı sonuçları gösterir; UYAP\'a yalnız "Sorgula…" ile gidilir.' }),
            l ? e('span', { sinif: 'sg-disi', metin: (disi.belirsiz != null
                    ? 'Kesinleşmesi belirsiz ' + sayi(disi.belirsiz) + ' borçlu (sorguda UYAP\'ta denetlenir). İstek atılmayanlar: kesinleşmemiş ' + sayi(disi.kesinlesmemis)
                        + ' · itirazlı / durdurulmuş ' + sayi(disi.durmus) + ' · pasif / beklemede ' + sayi(disi.pasif) + '. Listede olmayanlar:'
                    : 'Listede olmayanlar: takibi kesinleşmemiş ' + sayi(disi.kesinlesmemis) + ' borçlu (Kesinleştirme sekmesi) · pasif / beklemede ' + sayi(disi.pasif) + ' ·')
                + ' ipotek / rehin ' + sayi(disi.ipotek_rehin) + '. Sorgu ' + l.tazelik_gun + ' günden eskiyse “eskidi” sayılır (Ayarlar → Sorgu). Hücrede “sırada”: sorgu sırada bekliyor.' }) : null
        ], [l && l.rol_bilinmiyor ? 'Tarafımız bilinmeyen ' + sayi(l.rol_bilinmiyor) + ' borçlu listede yok (dosyanın tarafları henüz alınmamış): Dosya Listesi\'nde "UYAP\'tan al: Eksik taraflar".' : null]));

        // Tablo
        const sgSutun = gorunenSutunlar(SG_SUTUN, l);
        const basliklar = sgSutun.map(function(c) {
            const id = c.k || c.s;
            const dolu = !!(c.k && f[c.k]) || (id === 'dosya_no' && !!f.yil);
            const ok = f.sirala === c.s ? (f.yon === 'azalan' ? '↓' : '↑') : '';
            return e('th', { sinif: c.tur || c.s === 'hak' ? 'sg' : '' }, [e('button', { type: 'button', sinif: dolu ? 'dolu' : '', 'data-dl': id,
                'aria-expanded': d.sg.acik === id ? 'true' : 'false', 'aria-haspopup': 'dialog', title: (c.uzun || c.ad) + ': süzmek ya da sıralamak için tıklayın',
                onclick: function() { dlAc(c); } },
                [e('span', { metin: c.ad }), ok ? e('span', { sinif: 'ok', metin: ok }) : null, dolu ? e('span', { sinif: 'nokta', title: 'Süzgeç var' }) : null, huni()])]);
        });
        // Seçim: sayfadaki satırların hepsi seçiliyse başlık kutusu işaretlidir; basınca sayfadakileri seçer / bırakır.
        const sayfadakiler = ((l && l.satirlar) || []).map(function(s) { return s.bag; });
        const hepsiSecili = sayfadakiler.length > 0 && sayfadakiler.every(function(b) { return d.sg.secim.has(b); });
        const secimDegisti = function() { if (d.sg.plan) { sgCiz(); sgPlanHesapla(); } else sgCiz(); listeCubuguYenile(); };
        const tumKutu = e('input', { type: 'checkbox', checked: hepsiSecili, 'aria-label': 'Bu sayfadaki borçluların hepsini seç', title: 'Bu sayfadaki borçluların hepsini seç / bırak' });
        tumKutu.addEventListener('change', function() {
            sayfadakiler.forEach(function(b) { if (tumKutu.checked) d.sg.secim.add(b); else d.sg.secim.delete(b); });
            secimDegisti();
        });
        const tablo = e('table', { sinif: 'dl sgt' }, [e('thead', {}, [e('tr', {}, [e('th', { sinif: 'sec' }, [tumKutu])].concat(basliklar))])]);
        const silik = function(m, t) { return e('span', { sinif: 'silik', metin: m, title: t }); };
        const hucre = function(c, s) {
            if (c.tur) {
                const h = (s.sorgu || {})[c.k] || { durum: 'sorgulanmadi' };
                // Sırada bekleyen sorgu: sonucu yoksa hücrenin kendisi, varsa altında küçük işaret.
                const siraNot = h.sirada ? 'Sorgu sırasında bekliyor' + (h.sira_neden ? ' (' + h.sira_neden + ')' : '') : '';
                const sira = h.sirada ? e('span', { sinif: 'sg-sira', metin: 'sırada' }) : null;
                if (h.durum === 'yapilmaz') return e('td', { sinif: 'sg', title: 'Firma sorgusu yalnız kişi borçluda yapılır' }, [silik('·')]);
                if (h.durum === 'sorgulanmadi') {
                    return h.sirada ? e('td', { sinif: 'sg', title: siraNot }, [e('span', { sinif: 'sg-h sira', metin: 'sırada' })])
                                    : e('td', { sinif: 'sg', title: 'Sorgulanmadı' }, [silik('—')]);
                }
                const ne = (h.gun === 0 ? 'Bugün sorgulandı' : h.gun + ' gün önce sorgulandı') + ' (' + h.zaman + ')' + (siraNot ? ' · ' + siraNot : '');
                if (h.durum === 'engel') return e('td', { sinif: 'sg', title: 'Sorgulanamadı: ' + (h.hata || 'UYAP hata verdi') + ' · ' + ne }, [e('span', { sinif: 'sg-h engel', metin: 'ret' }), sira]);
                return e('td', { sinif: 'sg', title: c.uzun + ' · ' + ne }, [
                    e('span', { sinif: 'sg-h ' + h.durum, metin: h.durum === 'var' ? (h.ozet || 'var') : 'yok' }),
                    h.eski ? e('span', { sinif: 'sg-yas', title: 'Sorgu eskidi', metin: h.gun + ' gün' }) : null, sira]);
            }
            switch (c.k || c.s) {
                case 'birim': return e('td', { sinif: 'tek', title: s.birim }, [ikiSatir(s.birim, 0)]);
                case 'dosya_no': return e('td', { sinif: 'say' }, [e('span', { sinif: 'dno', metin: s.dosya_no })]);
                case 'alacakli': return e('td', { sinif: 'tek', title: s.alacaklilar.join('\n') },
                    s.alacaklilar.length ? [ikiSatir(s.alacaklilar[0], s.alacaklilar.length - 1)] : [silik('—')]);
                case 'borclu': return e('td', { sinif: 'tek', title: s.borclu + (s.kurum ? ' (kurum)' : '')
                        + (s.kesinlesme_metni ? ' — ' + s.kesinlesme_metni + (s.engel ? ': istek atılmaz' : '')
                            : (s.uyap_kesinlesti ? '' : ' — takibin kesinleştiği programın hesabıyla biliniyor; kesinleşme durumu UYAP\'tan henüz alınmadı')) },
                    [s.borclu]);
                case 'son': return e('td', { sinif: 'say' }, [s.son_gun == null ? silik('—', 'Hiç sorgulanmadı') : (s.son_gun === 0 ? 'bugün' : s.son_gun + ' gün önce')]);
                case 'hak': return e('td', { sinif: 'sg', title: s.hak == null ? 'Bugün bu dosyada sorgu yapılmadı; tam hak varsayılır' : 'Bugünkü sorgulardan sonra kalan ücretsiz hak' },
                    [s.hak == null ? silik('5') : String(s.hak)]);
                case 'grup': return e('td', { title: s.engel ? (s.kesinlesme_metni || s.grup_etiket) + ' — bu borçluya istek atılmaz'
                        : (s.denetlenecek ? s.kesinlesme_metni || s.grup_etiket : null) },
                    [e('span', { sinif: 'sg-hap', stil: 'background:' + ton(s.grup, 'zemin') + ';color:' + ton(s.grup, 'yazi'), metin: s.grup_etiket })]);
            }
            return e('td', {});
        };
        if (!l || !l.satirlar.length) {
            tablo.appendChild(e('tbody', {}, [e('tr', {}, [e('td', { colspan: String(sgSutun.length + 1), sinif: 'silik', stil: 'text-align:center;padding:26px' },
                [l ? 'Bu süzgece uyan borçlu yok. ' : 'Yükleniyor…',
                 l && herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', onclick: dlTumunuTemizle }) : null])])]));
        } else {
            l.satirlar.forEach(function(s) {
                const tr = hucreEtiketle(e('tr', {}, sgSutun.map(function(c) { return c.avukat ? avukatHucresi(s.avukatlar, l) : hucre(c, s); })), sgSutun);
                const kutu = e('input', { type: 'checkbox', sinif: 'sg-sec', checked: d.sg.secim.has(s.bag), 'aria-label': 'Borçluyu seç: ' + s.borclu + ' (' + s.dosya_no + ')',
                    onclick: function(ev) { ev.stopPropagation(); } });
                kutu.addEventListener('change', function() { if (kutu.checked) d.sg.secim.add(s.bag); else d.sg.secim.delete(s.bag); secimDegisti(); });
                tr.insertBefore(e('td', { sinif: 'sec', 'data-s': 'sec', onclick: function(ev) { ev.stopPropagation(); } }, [kutu]), tr.firstChild);
                tablo.appendChild(e('tbody', { sinif: 'tik' + (d.secili && d.secili.id === s.dosya ? ' sec' : ''), onclick: function() { dosyaAc(s.dosya); } }, [tr]));
            });
        }
        ana.appendChild(tabloKutusu(tablo, 'sorgu'));
        if (l && l.toplam > l.boyut) {
            const son = Math.max(1, Math.ceil(l.toplam / l.boyut));
            const git = function(n) { return function() { f.sayfa = n; yukle(); }; };
            ana.appendChild(e('div', { sinif: 'i-sayfa' }, [
                e('span', { metin: ((l.sayfa - 1) * l.boyut + 1) + '–' + Math.min(l.toplam, l.sayfa * l.boyut) + ' / ' + l.toplam + ' borçlu gösteriliyor' }),
                e('span', {}, [
                    e('button', { sinif: 'i-d kucuk', metin: '‹ Önceki', disabled: l.sayfa <= 1, onclick: git(l.sayfa - 1) }), ' ', l.sayfa + ' / ' + son, ' ',
                    e('button', { sinif: 'i-d kucuk', metin: 'Sonraki ›', disabled: l.sayfa >= son, onclick: git(l.sayfa + 1) })
                ])
            ]));
        }
        if (d.secili) panelCiz();
        let kendiKaydirma = false;
        if (yer > 0) { kendiKaydirma = true; ana.scrollTop = yer; setTimeout(function() { kendiKaydirma = false; }, 200); }
        ana.addEventListener('scroll', function() { if (kendiKaydirma) { kendiKaydirma = false; return; } if (d.sg.acik) dlKapat(); });
        if (d.sg.acik) dlAcilirCiz(odakVardi);
    }

    // ── Haciz (29.11.2026; plan Desktop\süreçler\haciz talebi takibi.md, 4. aşama; sunucu: src/icra_haciz_liste.rs) ──
    // Satır bir talep kalemi ya da talebe bağlanamayan işlemdir; adımları yan yana durur (talep ve karar, işlem, sonuç).
    // İki görünüm: "Bekleyen süreler" (kararı / işlemi / tebligat çıkışı / cevabı beklenenler ve düşmek üzere olan
    // hacizler) ve "Tümü". Görünüme özgü sütunlar, sütun sırası ve durum grupları sunucudan gelir; her görünüm kendi süzgeç
    // durumunu tutar. Sekme UYAP'a istek atmaz; "Haciz durumu…" seçili dosyalara, seçim yoksa süzgeçteki satırların
    // dosyalarına işler. Yerleşim 1366×768 ekrana göre sıkıdır: görünüm düğmeleri araç satırında, süzgeç satırı yalnız
    // süzgeç varken görünür, önemli sütunlar solda (tablo yana kayar).
    const HZ_ORTAK = {
        birim: { ad: 'İcra Dairesi', k: 'birim', s: 'birim' },
        dosya_no: { ad: 'Dosya No', k: 'dosya_no', s: 'dosya_no' },
        borclu: { ad: 'Borçlu', k: 'borclu', s: 'borclu' },
        alacakli: { ad: 'Alacaklı', k: 'alacakli', s: 'alacakli' },
        grup: { ad: 'Durum', k: 'grup', s: 'grup', kodlu: true },
        avukat: { ad: 'Avukat', k: 'avukat', s: 'avukat', kodlu: true, avukat: true }
    };
    const HZ_DUZEN = ['birim', 'dosya_no', 'borclu', 'grup', 'alacakli'];
    const HZ_TG = { ad: 'Haciz türü', k: 'tg', kodlu: true };
    // Dosyaya "Haciz durumu…" işi istek atmıyorsa nedeni (kullanıcı kuralı 29.11.2026: kayıt görünür, istek atılmaz).
    const HZ_ISTEK = {
        kesinlesmemis: 'Takip kesinleşmemiş: “Haciz durumu…” bu dosyaya UYAP isteği atmaz.',
        durmus: 'Takip itirazlı ya da durdurulmuş: “Haciz durumu…” bu dosyaya UYAP isteği atmaz.',
        pasif: 'Dosya ya da borçlu pasif / beklemede: “Haciz durumu…” bu dosyaya UYAP isteği atmaz.',
        ipotek_rehin: 'İpotek / rehin takibi: “Haciz durumu…” bu dosyaya UYAP isteği atmaz.'
    };
    // gorunum: etkin görünüm. durumlar: görünüm → liste durumu. gorunumler: görünüm düğmelerindeki sayılar (son gelen).
    // odak: son tıklanan satırın adımı (zincir kimliği); dosya kartında o adımın kartı işaretlenir ve bir kez öne kaydırılır.
    d.hz = { gorunum: 'bekleyen', durumlar: {}, gorunumler: null, odak: null, odakGosterildi: true };
    // Görünümün açılış süzgeci (Durum sütunu). "Haciz konabilir" açılışta yalnız iş çıkaran varlıkları gösterir:
    // haciz konabilir ve yeniden haciz (düşmüş, kaldırılmış, reddedilmiş); öteki gruplar kartlarından açılır.
    // Taleplerim'de elle tamamlananlar da açılışta gizli ("Elle tamamlandı" kartından açılır, oradan geri alınır).
    // Taleplerim'de sonuçlananlar da açılışta gizli ("Sonuçlandı" kartından ya da personel raporundan açılır).
    const HZ_ACILIS = { talep: '!eski\ntamam\nsonuc', bekleyen: '!eski', varlik: 'konabilir\nyeniden' };
    function hzDurum(g) {
        if (!d.hz.durumlar[g]) {
            const st = { gorunum: g, liste: null, acik: null, yazi: '', cizimImzasi: '', turSutun: null };
            st.sutun = HZ_DUZEN.map(function(k) { return HZ_ORTAK[k]; });
            st.suzgecler = st.sutun.concat([HZ_TG, SG_KUME, DL_YIL]);
            st.bos = function() {
                const f = { acilis_bas: '', acilis_son: '', sirala: '', yon: 'artan', sayfa: 1, sira: [] };
                st.suzgecler.forEach(function(c) { f[c.k] = ''; });
                return f;
            };
            st.filtre = st.bos();
            // Açılışta yıllar önceki yanıtsız bekleyişler görünmez; süzgeç kaldırılınca ya da kartına basılınca gelir.
            if (HZ_ACILIS[g]) st.filtre.grup = HZ_ACILIS[g];
            d.hz.durumlar[g] = st;
        }
        return d.hz.durumlar[g];
    }
    // Görünümün sütunları ilk yanıtta kurulur: sunucunun düzeni (`duzen`) ortak sütunlarla görünüm sütunlarını sıralar.
    function hzSutunlariKur(st, l) {
        if (st.turSutun || !l || !l.sutunlar) return;
        st.turSutun = {};
        l.sutunlar.forEach(function(c, i) {
            st.turSutun[c.k] = { ad: c.ad, k: c.k, s: c.k, kodlu: c.kodlu, tarih: c.tarih, sayisal: c.sayi && !c.tarih, sayi: c.sayi, genis: c.genis, alan: i };
        });
        const duzen = (l.duzen && l.duzen.length ? l.duzen : HZ_DUZEN.slice(0, 3).concat(l.sutunlar.map(function(c) { return c.k; }), HZ_DUZEN.slice(3)));
        st.sutun = duzen.map(function(k) { return HZ_ORTAK[k] || st.turSutun[k]; }).filter(Boolean);
        // Avukat sütunu borçlunun ardına (sunucunun düzeninde yok; yalnız birden çok avukat varken görünür).
        if (duzen.indexOf('avukat') < 0) st.sutun.splice(Math.max(0, st.sutun.indexOf(HZ_ORTAK.borclu)) + 1, 0, HZ_ORTAK.avukat);
        st.suzgecler = st.sutun.concat([HZ_TG, SG_KUME, DL_YIL]);
        st.suzgecler.forEach(function(c) { if (st.filtre[c.k] === undefined) st.filtre[c.k] = ''; });
    }
    function hzSorgusu(sayfasiz) { return 'gorunum=' + d.hz.gorunum + '&' + dlSorgusu(sayfasiz) + talepRaporSorgusu(); }
    // Taleplerim personel raporu (08.12.2026, kullanıcı: "bir personelin bugün yaptığı işi raporlayabilmesi"): tarih
    // aralığı ve personel; sunucu o aralıkta gönderilen ve tamamlanan / sonuçlanan talepleri döndürür.
    function talepRaporSorgusu() {
        const r = d.hz.gorunum === 'talep' && hzDurum('talep').rapor;
        if (!r) return '';
        return '&' + new URLSearchParams({ rapor_bas: r.bas, rapor_son: r.son || r.bas, personel: r.personel || '' }).toString();
    }
    function yerelGun(t) {
        const iki = function(n) { return (n < 10 ? '0' : '') + n; };
        return t.getFullYear() + '-' + iki(t.getMonth() + 1) + '-' + iki(t.getDate());
    }
    function talepRaporAc(r) {
        const st = hzDurum('talep');
        const ilk = !st.rapor;
        st.rapor = r;
        // Raporda bütün gruplar görünür (sonuçlanan ve elle tamamlananlar dahil); kapatınca açılış süzgecine dönülür.
        if (ilk) st.filtre.grup = '';
        st.filtre.sayfa = 1;
        yukle();
    }
    // Taleplerim kendiliğinden yenilenir (08.12.2026, kullanıcı: "Uyap penceresinde talep gönderdiğimde hala otomatik
    // olarak taleplerime düşmüyor"): kayıt sunucuda anında oluşuyordu ama açık liste yeniden yüklenmiyordu. Liste
    // öndeyken birkaç saniyede bir değişiklik imzası sorulur (yalnız büro veritabanı, UYAP'a istek yok); değiştiyse,
    // ayrıca dosya kartı kapanınca ya da pencereye dönülünce liste yenilenir. Kullanıcı bir süzgeç penceresinde ya da
    // kutuda yazıyorken yenilenmez.
    let talepImza = null, talepImzaSoruluyor = false;
    function talepGorunuyor() { return !!govde && onde() && !document.hidden && d.sekme === 'haciz' && d.hz.gorunum === 'talep'; }
    function talepMesgul() {
        const a = document.activeElement;
        return !!(hzDurum('talep').acik || d.tebPlan || (a && a.closest && a.closest('#cu-icra') && a.matches('input,select,textarea')));
    }
    async function talepImzaDenetle(zorla) {
        if (talepImzaSoruluyor || !talepGorunuyor()) return;
        talepImzaSoruluyor = true;
        try {
            const r = await istek('talep_imza');
            const degisti = talepImza !== null && r.imza !== talepImza;
            talepImza = r.imza;
            if ((degisti || zorla) && talepGorunuyor() && !talepMesgul()) yukle();
        } catch (x) { /* sessiz: bir sonraki denemede yeniden sorulur */ }
        talepImzaSoruluyor = false;
    }
    setInterval(function() { talepImzaDenetle(false); }, 5000);
    window.addEventListener('focus', function() { talepImzaDenetle(false); });
    document.addEventListener('visibilitychange', function() { if (!document.hidden) talepImzaDenetle(false); });
    // Dosya başka sekmede ya da UYAP'ın ödeme kutusunda büroya eklenince (buroya_ekle.js, kanal "cokluuyap-buro")
    // gösterilen liste yenilenir (kullanıcı 12.12.2026: "liste kendiliğinden yenilensin"). Kullanıcı bir alana yazarken
    // ya da süzgeç kutusu açıkken, sayfa gizliyken beklenir; sonra bir kez yenilenir.
    let buroYenilenecek = false;
    function buroDegistiyse() {
        if (!buroYenilenecek) return;
        if (!govde) { buroYenilenecek = false; return; }   // sayfa kapalı: açılınca zaten yüklenir
        const a = document.activeElement;
        if (document.hidden || d.kutu || (a && a.closest && a.closest('#cu-icra') && a.matches('input,select,textarea'))) return;
        buroYenilenecek = false;
        yukle();
    }
    let buroKanali = null;
    try { buroKanali = new BroadcastChannel('cokluuyap-buro'); } catch (x) {}
    if (buroKanali) buroKanali.onmessage = function() { buroYenilenecek = true; buroDegistiyse(); };
    setInterval(buroDegistiyse, 3000);
    document.addEventListener('visibilitychange', buroDegistiyse);
    function talepRaporKapat() {
        const st = hzDurum('talep');
        st.rapor = null;
        st.filtre.grup = HZ_ACILIS.talep;
        st.filtre.sayfa = 1;
        yukle();
    }
    async function talepExcel(dugme) {
        dugme.disabled = true;
        try {
            const r = await fetch(UC + 'taleplerim_excel?' + hzSorgusu(true), { cache: 'no-store', credentials: 'same-origin' });
            if (!r.ok) { let m = 'Excel hazırlanamadı (' + r.status + ').'; try { m = (await r.json()).error || m; } catch (x) {} throw new Error(m); }
            const ad = (/filename="([^"]+)"/.exec(r.headers.get('Content-Disposition') || '') || [])[1] || 'Taleplerim.xlsx';
            const url = URL.createObjectURL(await r.blob());
            const a = e('a', { href: url, download: ad, 'data-uyap-internal': '1', stil: 'display:none' });
            document.body.appendChild(a); a.click(); a.remove();
            setTimeout(function() { URL.revokeObjectURL(url); }, 30000);
            bildir('Excel indirildi: ' + ad);
        } catch (x) { bildir(x.message, 'hata'); }
        dugme.disabled = false;
    }
    // Rapor çubuğu: Bugün / Bu hafta / tarih aralığı, personel, özet; Excel (süzgeçteki bütün satırlar) ve
    // sonuçlananların listede kalacağı gün (büro ayarı).
    function talepRaporSatiri(l) {
        const st = hzDurum('talep'), r = st.rapor, tl = (l && l.talep) || {};
        const bugun = new Date(), bugunG = yerelGun(bugun);
        const pazartesi = new Date(bugun); pazartesi.setDate(bugun.getDate() - ((bugun.getDay() + 6) % 7));
        const haftaG = yerelGun(pazartesi);
        const personel = (r && r.personel) || '';
        const kisiSec = e('select', { 'aria-label': 'Personel', title: 'Raporu bir personelle sınırla: gönderdiği ve elle tamamladığı talepler. “Herkes”te aralıkta gönderilen ve sonuçlanan bütün talepler.',
            onchange: function() { talepRaporAc({ bas: (r && r.bas) || bugunG, son: (r && r.son) || bugunG, personel: kisiSec.value }); } },
            [e('option', { value: '', metin: 'Herkes' })].concat((tl.personeller || []).map(function(p) { return e('option', { value: p, metin: p, selected: p === personel }); })));
        const bas = e('input', { type: 'date', value: (r && r.bas) || '', 'aria-label': 'Rapor başlangıç günü', title: 'Rapor başlangıç günü' });
        const son = e('input', { type: 'date', value: (r && r.son) || '', 'aria-label': 'Rapor bitiş günü', title: 'Rapor bitiş günü (boşsa başlangıç günü)' });
        const aralik = function() { if (bas.value) talepRaporAc({ bas: bas.value, son: son.value && son.value >= bas.value ? son.value : bas.value, personel: kisiSec.value }); };
        bas.onchange = aralik; son.onchange = aralik;
        const hazir = function(ad, b, ipucu) {
            const on = !!(r && r.bas === b && (r.son || r.bas) === bugunG);
            return e('button', { sinif: 'i-d kucuk' + (on ? ' on' : ''), type: 'button', 'aria-pressed': on ? 'true' : 'false', metin: ad, title: ipucu,
                onclick: function() { talepRaporAc({ bas: b, son: bugunG, personel: kisiSec.value }); } });
        };
        const ozet = tl.rapor ? e('span', { sinif: 'alt', role: 'status', metin: '· ' + sayi(tl.rapor.gonderilen) + ' gönderilen · ' + sayi(tl.rapor.tamamlanan) + (tl.rapor.personel ? ' elle tamamlanan' : ' sonuçlanan / tamamlanan') }) : null;
        const ayar = tl.ayar || {};
        const gun = e('input', { type: 'number', min: '1', max: String(ayar.en_cok || 3650), value: String(ayar.sonuc_gun || ''), stil: 'width:64px', 'aria-label': 'Sonuçlananların listede kalacağı gün',
            title: 'Sonuçlanan ve elle tamamlanan talepler sonuç gününden sonra bu kadar gün listede kalır (büro ayarı). Rapor daha eskiye uzanırsa raporun ilk gününe kadar gösterilir.',
            onchange: async function() {
                const n = parseInt(gun.value, 10);
                try { await istek('talep_ayar', { sonuc_gun: n }); bildir('Sonuçlananlar ' + n + ' gün gösterilecek.', 'tamam'); yukle(); }
                catch (x) { bildir(x.message, 'hata'); gun.value = String(ayar.sonuc_gun || ''); }
            } });
        const excel = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Excel\'e aktar', title: 'Süzgeçteki bütün satırlar (bütün sayfalar) Excel dosyası olarak indirilir; raporda “Rapordaki iş” sütunu da eklenir.',
            onclick: function() { talepExcel(excel); } });
        return e('div', { sinif: 'i-secim hz-rapor', stil: 'display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:0 0 8px' }, [
            e('b', { metin: 'Personel raporu:' }),
            hazir('Bugün', bugunG, 'Bugün gönderilen ve sonuçlanan / tamamlanan talepler'),
            hazir('Bu hafta', haftaG, 'Pazartesiden bugüne gönderilen ve sonuçlanan / tamamlanan talepler'),
            bas, e('span', { metin: '–' }), son, kisiSec, ozet,
            r ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Raporu kapat', onclick: talepRaporKapat }) : null,
            e('div', { sinif: 'i-bosluk', stil: 'flex:1' }),
            excel,
            e('label', { sinif: 'alt', stil: 'display:inline-flex;gap:4px;align-items:center' }, [e('span', { metin: 'Sonuçlananlar:' }), gun, e('span', { metin: 'gün' })])
        ]);
    }
    function hzGorunumSec(g) {
        dlKapat();
        d.hz.gorunum = g;
        d.tebPlan = null;
        hzCiz();
        yukle();
    }
    function hzGorunumDugmeleri() {
        const adet = {};
        (d.hz.gorunumler || []).forEach(function(x) { adet[x.kod] = x.adet; });
        const dugme = function(kod, ad, ipucu) {
            const on = d.hz.gorunum === kod;
            return e('button', { sinif: 'i-d kucuk' + (on ? ' on' : ''), type: 'button', role: 'tab', 'aria-selected': on ? 'true' : 'false', 'data-gorunum': kod, title: ipucu,
                onclick: function() { if (!on) hzGorunumSec(kod); } },
                [e('span', { metin: ad }), adet[kod] != null ? e('small', { metin: sayi(adet[kod]) }) : null]);
        };
        if (d.hz.gorunum === 'talep') return e('div', { sinif: 'sg-alt hz-gorunum' }, [e('b', { metin: 'Taleplerim', title: 'Gönderilmiş talepler: tensibi beklenenler ve son günlerde sonuçlananlar' })]);
        return e('div', { sinif: 'sg-alt hz-gorunum', role: 'tablist', 'aria-label': 'Haciz görünümü' }, [
            dugme('bekleyen', 'Bekleyen süreler', 'Kararı, işlemi, tebligat çıkışı ya da cevabı beklenen haciz adımları ve düşmek üzere olan hacizler'),
            dugme('varlik', 'Haciz konabilir', 'Sorguda bulunan varlıklar: haczi olmayanlar, haczi düşmüş ya da kaldırılmış olanlar; önceki sorguyla karşılaştırma'),
            dugme('tumu', 'Tümü', 'Bütün haciz adımları: talep ve karar, işlem, sonuç')
        ]);
    }
    // Konan süzgeçler (etiketler), "Süzgeçler" penceresi ve "Süzgeçleri kaldır": yalnız süzgeç varken bir satır.
    function hzSuzgecSatiri(ana) {
        const st = D();
        const sira = dlSiraEsitle();
        if (!sira.length) return false;
        ana.appendChild(e('div', { sinif: 'i-secili i-dl-secili hz-suzgec' }, [e('span', { metin: 'Süzgeç:' })].concat(sira.map(function(k) {
            const c = st.suzgecler.find(function(x) { return x.k === k; });
            return e('span', { sinif: 'et' }, [
                e('button', { type: 'button', sinif: 'et-ad', title: 'Süzgeçleri göster (sırası ve kaldırma)', onclick: function() { dlAc('suzgecler'); } },
                    [e('span', { metin: c.ad + ':' }), e('b', { metin: dlSuzgecOzeti(c) })]),
                e('button', { type: 'button', sinif: 'et-x', metin: '✕', title: c.ad + ' süzgecini kaldır', 'aria-label': c.ad + ' süzgecini kaldır', onclick: function() { dlSuzgecKaldir(k); } })
            ]);
        }), [
            e('button', { type: 'button', sinif: 'i-d kucuk dolu', 'data-dl': 'suzgecler', 'aria-haspopup': 'dialog', 'aria-expanded': st.acik === 'suzgecler' ? 'true' : 'false',
                title: 'Konan süzgeçler: kaldırın ya da sürükleyerek sırasını değiştirin', onclick: function() { dlAc('suzgecler'); } },
                [huni(), e('span', { metin: 'Süzgeçler (' + sira.length + ')' })]),
            e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', onclick: dlTumunuTemizle })
        ])));
        return true;
    }
    // Sayı, dosya seçimi ve kısa açıklama tek satırda. Seçim Süreçler ve Tebligatlar ile ortaktır (d.secim): toplu iş,
    // seçim varsa yalnız seçili dosyalara işler.
    function hzSecimSatiri(l, gorunum) {
        const bekleyen = gorunum === 'bekleyen', varlik = gorunum === 'varlik', talep = gorunum === 'talep';
        const toplam = l ? l.dosya_sayisi : 0;
        const tumu = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Süzgeçteki ' + sayi(toplam) + ' dosyayı seç', disabled: !toplam,
            title: 'Süzgeçteki bütün satırların dosyalarını seçer (bütün sayfalar); önceki seçime eklenir. Seçim varsa “Haciz durumu…” yalnız seçili dosyalara, yoksa süzgeçteki satırların dosyalarına işler.',
            onclick: async function() {
                tumu.disabled = true;
                try { (await istek('haciz_dosya_kimlikleri?' + hzSorgusu(true))).forEach(function(x) { d.secim.add(x); }); secimYaz(); }
                catch (x) { bildir(x.message, 'hata'); }
                tumu.disabled = false;
            } });
        const uzun = (talep
            ? 'Gönderilmiş ama tensip zaptına bağlanmamış talepler: portal haciz talepleri, genel / tebligat talepleri ve programdan gönderilip UYAP evrak listesinde henüz görülmeyenler. Tensip ancak evrak listesi alınınca görünür: dosyaları seçip “Haciz durumu…” ile evrak listelerini alın. En eski talep üstte. Tensibi (hesaba aktarma talebinde dekontu) gelenler “Sonuçlandı” kartındadır; personel raporu ve Excel aşağıdaki çubukta.'
            : bekleyen
            ? 'Süresi beklenen haciz adımları: karar, işlem, tebligat çıkışı, cevap ve düşmek üzere olan hacizler. En çok geciken en üsttedir.'
            : varlik
            ? 'Her satır borçlu sorgusunda bulunan bir varlıktır (araç, taşınmaz hissesi, banka, işveren, alacaklı olduğu dosya). Durum üç kaynaktan çıkar: son sorgu, bir önceki sorgu ve dosyanın haciz adımları. Araç ve taşınmazda sorgunun gösterdiği haciz esas alınır; bankada ve maaşta tebligat kayıtları.'
            : 'Her satır bir haciz talebi kalemi ya da talebe bağlanamayan işlemdir; satırlar dosya başına gruplanır.')
            + (varlik ? ' Sorgusu yapılmamış borçlunun varlığı bu listede yoktur (Sorgu sekmesinden sorgulanır).' : ' Bilgiler kayıtlı evrak listesi, tebligatlar ve okunan belgelerden gelir.')
            + (l && l.rol_disi ? ' Alacaklı vekili olmadığımız ya da tarafımızın bilinmediği dosyalardaki ' + sayi(l.rol_disi) + ' kayıt listede yoktur.' : '');
        return e('div', { sinif: 'i-secim hz-secim', stil: 'display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:0 0 8px' }, [
            e('span', { sinif: 'i-dl-sayi', role: 'status' }, l ? [e('b', { metin: sayi(l.toplam) }), ' satır · ' + sayi(l.dosya_sayisi) + ' dosya'] : []),
            mEk(tumu),
            mEk(e('button', { sinif: 'i-d kucuk i-secim-birak', type: 'button', metin: 'Seçimi kaldır', disabled: !d.secim.size,
                title: 'Seçili dosyaların hepsini bırakır (öteki sekmelerde seçilenler dahil)', onclick: function() { d.secim.clear(); secimYaz(); } })),
            mEk(e('span', { sinif: 'i-secim-sayi alt', metin: d.secim.size ? d.secim.size + ' dosya seçili' : 'Seçili dosya yok' })),
            mEk(e('span', { sinif: 'alt hz-not', title: uzun,
                metin: '· ' + (talep ? 'En eski talep üstte; tensip evrak listesi alınınca görünür.' : bekleyen ? 'En çok geciken üstte.' : varlik ? 'Satır: sorguda bulunan varlık.' : 'Satır: haciz talebi kalemi ya da işlemi.') + ' Liste UYAP\'a istek atmaz.' }))
        ]);
    }
    // Taleplerim (07.12.2026, kullanıcı isteği): kabule ilişkin tensip bulunmayan ama işi yapılmış talep elle
    // "Tamamlandı" işaretlenir; satır "Elle tamamlandı" grubuna geçer (açılışta gizli), oradan "Geri al" ile döner.
    // Yalnız büro veritabanına yazar; UYAP'a istek atmaz.
    function talepTamamDugmesi(s) {
        // Tensip / dekont / karar ile kendiliğinden sonuçlanan talepte işaret gerekmez.
        if (s.grup === 'sonuc') return null;
        const geri = s.grup === 'tamam';
        const b = e('button', { sinif: 'i-d kucuk', type: 'button', stil: 'margin-left:6px', metin: geri ? 'Geri al' : '✓ Tamamlandı',
            title: geri ? 'Elle tamamlandı işaretini kaldırır; talep yeniden bekleyen talepler arasında görünür.'
                : 'Tensip görünmese de bu talebin işi yapıldıysa işaretleyin: satır “Elle tamamlandı” grubuna geçer (açılışta gizli). Geri alınabilir. UYAP\'a istek atmaz.',
            onclick: async function(ev) {
                ev.stopPropagation();
                b.disabled = true;
                try {
                    await istek('talep_tamam', { anahtar: s.a, dosya: s.dosya, geri: geri });
                    bildir(geri ? 'İşaret kaldırıldı: ' + s.dosya_no : 'Tamamlandı olarak işaretlendi: ' + s.dosya_no + ' (“Elle tamamlandı” kartında)', 'tamam');
                    yukle();
                } catch (x) { bildir(x.message, 'hata'); b.disabled = false; }
            } });
        return b;
    }
    function hzCiz() {
        const st = hzDurum(d.hz.gorunum);
        const odakVardi = !!(document.activeElement && document.activeElement.closest && document.activeElement.closest('.i-dlp'));
        const eskiAna = govde.querySelector('.i-ana');
        const imza = hzSorgusu();
        const yer = eskiAna && st.cizimImzasi === imza ? eskiAna.scrollTop : 0;
        st.cizimImzasi = imza;
        bos(govde);
        dlAcilirKaldir();
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const f = st.filtre, l = st.liste;
        const bekleyen = st.gorunum === 'bekleyen', varlik = st.gorunum === 'varlik';
        const adetler = function(k) { const m = {}; ((l && l.secenekler && l.secenekler[k]) || []).forEach(function(o) { m[o.deger] = o.adet; }); return m; };

        // Araç satırı: görünüm, tür düğmeleri, "UYAP'tan al".
        const turAdet = adetler('tg');
        const turDugme = function(kod, ad) {
            const on = (f.tg || '') === kod;
            return e('button', { sinif: 'i-d kucuk' + (on ? ' on' : ''), type: 'button', 'aria-pressed': on ? 'true' : 'false', 'data-tg': kod || 'tumu',
                metin: ad + (kod && l ? ' (' + sayi(turAdet[kod] || 0) + ')' : ''), onclick: function() { if (!on) dlUygula('tg', kod); } });
        };
        const suruyor = gtSuruyor();
        const planAcik = tebPlanGecerli();
        ana.appendChild(e('div', { sinif: 'i-arac' }, [
            hzGorunumDugmeleri(),
            e('div', { sinif: 'i-bosluk' }), mAracDugmesi(ana),
            e('div', { sinif: 'sg-kume m-ek', role: 'group', 'aria-label': 'Haciz türü' },
                [e('span', { metin: 'Tür' }), turDugme('', 'Tümü')].concat(((l && l.turler) || []).map(function(t) { return turDugme(t.kod, t.etiket); }))),
            e('div', { sinif: 'i-is-grubu m-ek', role: 'group', 'aria-label': 'UYAP\'tan al' }, [
                e('span', { sinif: 'i-is-etiket', metin: 'UYAP\'tan al:' }),
                st.gorunum === 'talep'
                    ? e('button', { sinif: 'i-d ana', type: 'button', metin: 'Talep sonuçları…', 'aria-label': 'Talep sonuçlarını UYAP\'tan al', 'data-is': 'haciz', disabled: suruyor,
                        'aria-pressed': planAcik ? 'true' : null,
                        title: suruyor ? SUREN_IS_IPUCU : 'Seçili dosyaların, seçim yoksa süzgeçteki satırların dosyalarının evrak listesi alınır: gelen tensip zaptları taleplerle eşleşir, sonuçlar (kabul, ret, kısmen kabul) güncellenir. Aynı listeyle tebligatlar ve haciz adımları da güncellenir. Başlamadan önce istek sayısı gösterilir.',
                        onclick: hacizPlanAc })
                    : e('button', { sinif: 'i-d ana', type: 'button', metin: 'Haciz durumu…', 'aria-label': 'Haciz durumunu UYAP\'tan al', 'data-is': 'haciz', disabled: suruyor,
                    'aria-pressed': planAcik ? 'true' : null,
                    title: suruyor ? SUREN_IS_IPUCU : 'Seçili dosyaların, seçim yoksa süzgeçteki satırların dosyalarının evrak listesi alınır; haciz adımları güncellenir, gereken belgeler okunur. Başlamadan önce istek sayısı ve okunacak belgeler gösterilir.',
                    onclick: hacizPlanAc })
            ])
        ]));
        if (planAcik) ana.appendChild(tebPlanKutusu(d.tebPlan));
        if (gtGorunsun()) ana.appendChild(gtPaneli());

        // Kartlar: durum grupları (basınca yalnız o grup). "Bekleyen süreler"de karttan çıkınca açılış süzgecine dönülür.
        const uzere = (l && l.uzere_gun) || 60, eskiGun = (l && l.eski_gun) || 60;
        const ipuclari = {
            karar: 'Portal talebi gönderildi; tensip zaptı (karar) henüz görünmüyor.',
            islem: 'Sonucu beklenen haciz adımları: kabul edildi ya da yazı yazıldı; işlem, tebligat ya da cevap bekleniyor. İade dönen tebligatlar da buradadır.',
            red: 'Talep reddedildi ya da tapu şerhi işleyemedi; gerekçe Sonuç sütunundadır.',
            var: 'Haciz uygulandı ya da beklenen cevaplar geldi.',
            uzere: 'Haczin son gününe ' + uzere + ' günden az kaldı (araç, taşınmaz ve taşınırda süre bir yıldır).',
            dustu: 'Haczin bir yıllık süresi doldu. Satış istendiyse haciz düşmez; o bilgi Satış sekmesiyle gelecek.',
            okunmadi: 'İşlem evrakı var ama içeriği okunmadı (araçta ekleme ile kaldırma aynı tür evraktır). “Haciz durumu…” belgeyi okur.',
            kaldirildi: 'Son evrak haczin kaldırıldığını gösteriyor.',
            talep: 'Eski tür talep: yalnız talebin varlığı bilinir; işlemleri ayrı satırlardadır.',
            gecikti: 'Beklenen süre doldu (başlangıcı son ' + eskiGun + ' gün içinde).',
            surede: 'Süre henüz dolmadı.',
            dusme: 'Haczin son gününe ' + uzere + ' günden az kaldı.',
            belirsiz: 'Kısmen kabul ya da kararı okunamayan tensip: kalemin kabul edildiği kesin değil; gecikme sayılmaz.',
            eski: 'Başlangıcı ' + eskiGun + ' günden eski, yanıtsız kalmış bekleyişler. Açılışta gösterilmez.'
        };
        if (st.gorunum === 'talep') Object.assign(ipuclari, {
            gecikti: 'Talepten sonra 3 iş günü geçti, tensip zaptı görünmüyor. Evrak listesini alın; yine yoksa daireyi arayın.',
            bekliyor: 'Talep gönderildi; tensip için süre henüz dolmadı.',
            gorulmedi: 'Programdan gönderildi ama dosyanın evrak listesinde henüz görülmedi: evrak listesini alın.',
            belirsiz: 'Talepten sonra tensip zaptı var ama eki okunamadığı için bu talebe ait olup olmadığı bilinmiyor.',
            eski: 'Talebi ' + eskiGun + ' günden eski kayıtlar. Açılışta gösterilmez.',
            tamam: 'Tensip görünmese de işi yapıldığı için elle “Tamamlandı” işaretlenen talepler. Açılışta gösterilmez; satırdaki “Geri al” ile işaret kaldırılır.',
            sonuc: 'Tensip zaptı (karar) gelen talepler; borçlu ödemelerinin hesaba aktarılması talebinde reddiyat banka ödeme dekontu da sonuçtur. Sonuç gününden sonra ' + (((l && l.talep && l.talep.ayar) || {}).sonuc_gun || 30) + ' gün görünür. Açılışta gösterilmez.'
        });
        // "Haciz konabilir" görünümünün grupları (varlık başına).
        if (varlik) Object.assign(ipuclari, {
            konabilir: 'Sorguda görünen ama haczimiz olmayan varlıklar. Araç ve taşınmazda sorgu haczimizi göstermiyor; bankada o bankaya ihbarname, maaşta o işverene yazı gitmemiş.',
            yeniden: 'Yeniden haciz konabilir: haczimiz düşmüş ya da kaldırılmış, talep reddedilmiş, tebligat iade dönmüş, ya da banka “hesap yok” dedikten sonra sorguda hesap görünmüş. Nedeni satırda yazar.',
            belirsiz: 'Dosyada bu türde haciz adımı var ama hangi varlığa ait olduğu bilinmiyor (belgesi okunmadı). “Haciz durumu…” belgeyi okuyunca kesinleşir.',
            surecte: 'Talep, karar, işlem, tebligat ya da cevap bekleniyor.',
            hacizli: 'Haczimiz var: araç ve taşınmazda sorgu ya da işlem evrakı gösteriyor; bankada ihbarname tebliğ edilmiş ve cevap gelmiş.',
            uzere: 'Haczimizin son gününe ' + uzere + ' günden az kaldı (araç ve taşınmazda süre bir yıldır).',
            yok: 'Önceki sorguda görünen varlık son sorguda yok (satılmış, devredilmiş ya da hesap kapanmış olabilir).'
        });
        const grupAdet = adetler('grup'), tonlar = {};
        const varsayilan = HZ_ACILIS[st.gorunum] || '';
        const kartlar = ((l && l.gruplar) || []).map(function(g) {
            tonlar[g.kod] = g.ton || 'notr';
            const on = (f.grup || '') === g.kod;
            return e('button', { sinif: 'i-asama' + (on ? ' on' : ''), type: 'button', title: ipuclari[g.kod] || g.etiket, 'aria-pressed': on ? 'true' : 'false', 'data-grup': g.kod,
                onclick: function() { dlUygula('grup', on ? varsayilan : g.kod); } },
                [e('div', { sinif: 'n', metin: sayi(grupAdet[g.kod] || 0) }), e('div', { sinif: 't', metin: g.etiket }), e('i', { stil: 'background:var(--cu-d-' + tonlar[g.kod] + ')' })]);
        });
        ana.appendChild(sifirKartGizle(e('div', { sinif: 'i-asamalar hz-kartlar', role: 'group', 'aria-label': 'Durum grupları' }, kartlar)));
        const herhangi = hzSuzgecSatiri(ana);
        ana.appendChild(hzSecimSatiri(l, st.gorunum));
        if (st.gorunum === 'talep') ana.appendChild(talepRaporSatiri(l));

        // Tablo
        const gSutun = gorunenSutunlar(st.sutun, l);
        const basliklar = gSutun.map(function(c) {
            const id = c.k || c.s;
            const dolu = !!(c.k && f[c.k]) || (id === 'dosya_no' && !!f.yil);
            const ok = f.sirala === c.s ? (f.yon === 'azalan' ? '↓' : '↑') : '';
            return e('th', {}, [e('button', { type: 'button', sinif: dolu ? 'dolu' : '', 'data-dl': id,
                'aria-expanded': st.acik === id ? 'true' : 'false', 'aria-haspopup': 'dialog', title: c.ad + ': süzmek ya da sıralamak için tıklayın',
                onclick: function() { dlAc(c); } },
                [e('span', { metin: c.ad }), ok ? e('span', { sinif: 'ok', metin: ok }) : null, dolu ? e('span', { sinif: 'nokta', title: 'Süzgeç var' }) : null, huni()])]);
        });
        const tablo = e('table', { sinif: 'dl sgt hz' }, [e('thead', {}, [e('tr', {}, [e('th', { sinif: 'sec' })].concat(basliklar))])]);
        const silik = function(m, t) { return e('span', { sinif: 'silik', metin: m, title: t }); };
        // Metin hücrenin içinde kırpılır (hz-kirp): tablo, kırpılmamış metnin genişliğine göre şişmez.
        const kirp = function(m, ek) { return e('span', { sinif: 'hz-kirp' + (ek ? ' ' + ek : ''), metin: m }); };
        const coklu = function(liste) { return liste.length ? [kirp(liste[0]), liste.length > 1 ? e('span', { sinif: 'fazla', metin: '+' + (liste.length - 1) }) : null] : [silik('—')]; };
        // ilk: dosyanın (art arda gelen satırlarının) ilki; yinelenen dosya hücreleri soluk.
        const hucre = function(c, s, ilk) {
            if (c.alan != null) {
                const a = (s.alan || [])[c.alan], m = a && a.m;
                if (!m) return e('td', { sinif: c.sayi ? 'say' : '', title: (a && a.ek) || '' }, [silik('—')]);
                const ton = a.ton ? 'hz-adim ' + a.ton : '';
                return e('td', { sinif: (c.genis ? 'hz-genis' : 'say') + (c.k === 'konu' ? ' ana-kayit' : ''), title: m + (a.ek ? '\n' + a.ek : '') },
                    [c.genis ? kirp(m, ton) : ton ? e('span', { sinif: ton, metin: m }) : m]);
            }
            switch (c.k) {
                case 'birim': return e('td', { sinif: ilk ? '' : 'tekrar', title: s.birim }, [kirp(s.birim)]);
                // Devredilen dosyada numara "yeni - ( eski )" biçimindedir: hücrede kırpılır, tamamı ipucunda.
                case 'dosya_no': return e('td', { sinif: 'say' + (ilk ? '' : ' tekrar'), title: s.dosya_no }, [e('span', { sinif: 'dno hz-kirp', metin: s.dosya_no }),
                    ilk && HZ_ISTEK[s.istek] ? e('span', { sinif: 'hz-istek', title: HZ_ISTEK[s.istek], metin: 'istek atılmaz' }) : null]);
                case 'alacakli': return e('td', { sinif: ilk ? '' : 'tekrar', title: s.alacaklilar.join('\n') }, coklu(s.alacaklilar));
                case 'borclu': return e('td', { sinif: ilk ? '' : 'tekrar', title: s.borclular.join('\n') }, coklu(s.borclular));
                case 'grup': {
                    const ton = tonlar[s.grup] || 'notr';
                    return e('td', {}, [e('span', { sinif: 'sg-hap', stil: 'background:var(--cu-d-' + ton + '-zemin);color:var(--cu-d-' + ton + '-yazi)', metin: s.grup_etiket }),
                        st.gorunum === 'talep' && s.a ? talepTamamDugmesi(s) : null]);
                }
            }
            return e('td', {});
        };
        if (!l || !l.satirlar.length) {
            tablo.appendChild(e('tbody', {}, [e('tr', {}, [e('td', { colspan: String(gSutun.length + 1), sinif: 'silik', stil: 'text-align:center;padding:26px' },
                [l ? (st.gorunum === 'talep' && st.rapor ? 'Bu aralıkta rapora girecek talep yok. '
                    : st.gorunum === 'talep' && !herhangi ? 'Tensibe bağlanmamış talep yok. '
                    : bekleyen && !herhangi ? 'Süresi beklenen haciz adımı yok. '
                    : varlik && !l.genel_toplam ? 'Sorgusu yapılmış borçlu yok: varlıklar Sorgu sekmesinden sorgulandıkça burada görünür. '
                    : 'Bu süzgece uyan kayıt yok. ') : 'Yükleniyor…',
                 l && herhangi ? e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır', onclick: dlTumunuTemizle }) : null])])]));
        } else {
            // Ardışık aynı dosyanın satırları bir grup (tbody); seçim kutusu grubun ilk satırındadır. Satırın başındaki
            // ince şerit durum grubunun rengidir (Durum sütunu sağda kalsa da grup bir bakışta görülür).
            let grup = null, onceki = null;
            l.satirlar.forEach(function(s) {
                const ilk = s.dosya !== onceki;
                if (ilk) {
                    grup = e('tbody', { sinif: 'tik sgt-dosya' + (d.secili && d.secili.id === s.dosya ? ' sec' : ''),
                        onclick: (function(id) { return function() { d.panelSekme = 'haciz'; dosyaAc(id); }; })(s.dosya) });
                    tablo.appendChild(grup);
                }
                onceki = s.dosya;
                const tr = hucreEtiketle(e('tr', { sinif: ilk ? '' : 'ek' }, gSutun.map(function(c) { return c.avukat ? avukatHucresi(s.avukatlar, l) : hucre(c, s, ilk); })), gSutun);
                tr.addEventListener('click', function() { d.hz.odak = s.z; d.hz.odakGosterildi = false; });
                const secHucre = e('td', { sinif: 'sec', 'data-s': 'sec', stil: 'box-shadow:inset 3px 0 0 var(--cu-d-' + (tonlar[s.grup] || 'notr') + ')',
                    onclick: function(ev) { ev.stopPropagation(); } });
                if (ilk) {
                    const kutu = e('input', { type: 'checkbox', sinif: 'i-dosya-sec', 'data-dosya': String(s.dosya), checked: d.secim.has(s.dosya),
                        'aria-label': 'Dosyayı seç: ' + s.birim + ' ' + s.dosya_no });
                    kutu.addEventListener('change', function() { if (kutu.checked) d.secim.add(s.dosya); else d.secim.delete(s.dosya); secimYaz(); });
                    secHucre.appendChild(kutu);
                }
                tr.insertBefore(secHucre, tr.firstChild);
                grup.appendChild(tr);
            });
        }
        ana.appendChild(tabloKutusu(tablo, 'haciz-' + st.gorunum));
        if (l && l.toplam > l.boyut) {
            const son = Math.max(1, Math.ceil(l.toplam / l.boyut));
            const git = function(n) { return function() { f.sayfa = n; yukle(); }; };
            ana.appendChild(e('div', { sinif: 'i-sayfa' }, [
                e('span', { metin: ((l.sayfa - 1) * l.boyut + 1) + '–' + Math.min(l.toplam, l.sayfa * l.boyut) + ' / ' + l.toplam + ' satır gösteriliyor' }),
                e('span', {}, [
                    e('button', { sinif: 'i-d kucuk', metin: '‹ Önceki', disabled: l.sayfa <= 1, onclick: git(l.sayfa - 1) }), ' ', l.sayfa + ' / ' + son, ' ',
                    e('button', { sinif: 'i-d kucuk', metin: 'Sonraki ›', disabled: l.sayfa >= son, onclick: git(l.sayfa + 1) })
                ])
            ]));
        }
        if (d.secili) panelCiz();
        let kendiKaydirma = false;
        if (yer > 0) { kendiKaydirma = true; ana.scrollTop = yer; setTimeout(function() { kendiKaydirma = false; }, 200); }
        ana.addEventListener('scroll', function() { if (kendiKaydirma) { kendiKaydirma = false; return; } if (st.acik) dlKapat(); });
        if (st.acik) dlAcilirCiz(odakVardi);
    }

    // ── Tebligatlar (19.11.2026; Python Barkod Sorgu ekranının karşılığı) ──
    // Her tebligat bir satır; borçluya bağlanmayan zarflar (banka, işveren, vekil, üçüncü kişi) da muhatap adıyla
    // listede. Her sütunda "yaz ya da seç" süzgeci (Süreçler ile aynı kutular, Tümünü seç / hariç dahil) ve başlığa
    // tıklayınca sıralama. Sıralama dosyaların sırasını belirler: bir dosyanın zarfları bölünmez, kendi içinde eskiden
    // yeniye kalır. Seçim dosya başınadır ve Süreçler ile ortaktır (toplu düğmeler seçili dosyalara işler).
    // Sütunlar: k = süzgeç anahtarı (yoksa süzgeçsiz), s = sıralama alanı, h = hücre içeriği.
    const TEB_SUTUN_TANIM = [
        { ad: 'İcra Dairesi', k: 'birim', s: 'birim', tekrar: true, h: function(t) { return t.birim; } },
        { ad: 'Dosya No', k: 'dosya_no', s: 'dosya_no', tekrar: true, h: function(t) {
            return [e('div', { sinif: 'dno', metin: t.dosya_no }), t.acik ? null : e('div', { sinif: 'alt', metin: t.dosya_durumu || 'Kapalı' })]; } },
        { ad: 'Dosya Türü', k: 'dosya_tur', s: 'dosya_tur', kodlu: true, tekrar: true, h: function(t) { return t.dosya_tur; } },
        // Dosyadaki rolümüz (Dosya Listesi ile aynı hesap): 3. kişi / borçlu vekili olunan dosyalar süzgeçle ayrılır.
        { ad: 'Tarafımız', k: 'rol', s: 'rol', kodlu: true, tekrar: true, h: function(t) { return t.rol_etiket || e('span', { sinif: 'silik', metin: '—' }); } },
        { ad: 'Takip Şekli', k: 'takip', s: 'takip', tekrar: true, h: function(t) { return t.takip || e('span', { sinif: 'silik', metin: '—', title: 'Takip türü UYAP\'tan henüz alınmadı' }); } },
        { ad: 'Alacaklı', k: 'alacakli', s: 'alacakli', tekrar: true, h: function(t) { return t.alacakli || '—'; } },
        { ad: 'Borçlu / Muhatap', k: 'borclu', s: 'borclu', h: function(t) { return t.borclu || e('span', { sinif: 'silik', metin: '(muhatap belirsiz)' }); } },
        { ad: 'Muhatap Türü', k: 'muhatap', s: 'muhatap', kodlu: true, h: function(t) { return t.muhatap_etiket; } },
        { ad: 'Barkod', k: 'barkod', s: 'barkod', h: function(t) { return t.barkod || e('span', { sinif: 'silik', metin: t.elektronik ? 'E-tebligat' : '—' }); } },
        { ad: 'Grup', k: 'grup', s: 'grup', kodlu: true, h: function(t) { return t.grup; } },
        // Tür sabit gruplardandır; memurun zarfa yazdığı asıl içerik altında (aynı tür farklı yazılabiliyor).
        { ad: 'Tebligat Türü', k: 'tur', s: 'tur', h: function(t) {
            const tur = t.tur || e('span', { sinif: 'silik', metin: '(türü yok)' });
            return t.zarf_icerigi && t.zarf_icerigi !== t.tur ? [tur, e('div', { sinif: 'alt uzun', title: 'Zarf içeriği: ' + t.zarf_icerigi, metin: t.zarf_icerigi })] : tur; } },
        // 89/1-2-3: belgede yazıyorsa okunur; yazmıyorsa tahmin edilmez, kullanıcı seçer (kullanıcı kararı 20.11.2026).
        { ad: '89', k: 'haciz', s: 'haciz', kodlu: true, h: function(t) { return t.haciz_turu ? hacizSirasiHucresi(t) : ''; } },
        { ad: 'Evrak Tarihi', s: 'evrak', h: function(t) { return t.evrak_tarihi; } },
        { ad: 'Tebliğ / Son Durum', k: 'teblig', s: 'teblig', h: function(t) {
            return t.ptt_durumu ? e('div', { sinif: 'uzun', title: t.ptt_durumu, metin: t.ptt_durumu }) : e('span', { sinif: 'silik', metin: t.elektronik ? '—' : 'PTT\'de henüz sorgulanmadı' }); } },
        { ad: 'Tebliğ / İade Tarihi', s: 'islem', h: function(t) { return t.son_islem_tarihi; } },
        { ad: 'Teslim Şekli / İade Nedeni', k: 'teslim', s: 'teslim', h: function(t) { return t.teslim_sekli; } },
        { ad: 'Mazbata', k: 'mazbata', s: 'mazbata', kodlu: true, h: function(t) {
            return mazbataHucresi(t); } },
        { ad: 'Yeniden Tebliğ Talebi', k: 'yeniden', s: 'yeniden', kodlu: true, h: function(t) { return t.yeniden ? 'Talep edildi' : ''; } },
        { ad: 'E-tebligat', k: 'elektronik', s: 'elektronik', kodlu: true, h: function(t) { return t.elektronik ? 'E-tebligat' : 'Fiziki'; } },
        { ad: 'Kesinleşme', k: 'kesinlesme', s: 'kesinlesme', kodlu: true, h: function(t) {
            return t.kesinlesme ? t.kesinlesme : e('span', { sinif: 'silik', metin: '—', title: t.kesinlesme_neden || 'Henüz hesaplanmadı' }); } }
    ];
    // Sütun sırası (1.12.2026): kime, hangi tebligat, ne oldu önce gelir; dosyanın öteki bilgileri sağda (1366 genişlikte
    // "Tebliğ / Son Durum" ekranın dışında kalıyordu).
    const TEB_ONCE = ['İcra Dairesi', 'Dosya No', 'Borçlu / Muhatap', 'Tebligat Türü', 'Tebliğ / Son Durum', 'Tebliğ / İade Tarihi', 'Mazbata', 'Kesinleşme'];
    const TEB_SUTUN = TEB_ONCE.map(function(ad) { return TEB_SUTUN_TANIM.find(function(c) { return c.ad === ad; }); })
        .concat(TEB_SUTUN_TANIM.filter(function(c) { return TEB_ONCE.indexOf(c.ad) < 0; }));
    const TEB_SUZGEC = TEB_SUTUN.filter(function(c) { return c.k; }).map(function(c) { return { k: c.k, ad: c.ad === '89' ? '89 sırası' : c.ad, kodlu: !!c.kodlu }; });
    function hacizSirasiHucresi(t) {
        if (t.haciz_sirasi) return e('span', { title: 'Haciz ihbarnamesi sırası', metin: '89/' + t.haciz_sirasi });
        const kap = e('span', { sinif: 'h89' });
        const sor = e('button', { sinif: 'i-d kucuk', type: 'button', metin: '?', title: 'Belgede 89 sırası yazmıyor. Seçmek için tıklayın.',
            onclick: function(ev) {
                ev.stopPropagation();
                bos(kap);
                [1, 2, 3].forEach(function(n) {
                    kap.appendChild(e('button', { sinif: 'i-d kucuk', type: 'button', metin: '89/' + n, onclick: async function(ev2) {
                        ev2.stopPropagation();
                        try { await istek('haciz_sirasi', { tebligat: t.id, sira: n }); t.haciz_sirasi = n; bildir('89/' + n + ' kaydedildi.'); yukle(); }
                        catch (x) { bildir(x.message, 'hata'); }
                    } }));
                });
            } });
        kap.appendChild(sor);
        return kap;
    }
    // Grup çubuğu: her grubun (diğer süzgeçler uygulanmış hâlde) tebligat sayısı; tıklayınca o gruba süzülür.
    function tebGrupCubugu(l, f, yenile) {
        const say = (l && l.secenekler && l.secenekler.grup) || [];
        if (!say.length) return null;
        const sira = ['Ödeme / İcra Emri', 'Tahliye Emri', 'Haciz İhbarnamesi (89)', 'Banka', 'Bankadan Gelen Cevap', 'Maaş', '103 Davetiyesi',
            'Kıymet Takdiri', 'Satış İlanı', 'Sıra Cetveli / Derece Kararı', 'Muhtıra', 'Borca İtiraz', 'Bilirkişi Raporu', 'Tensip Zaptı',
            'İcra Dairesi Genel Yazı', 'Diğer'];
        const liste = say.slice().sort(function(a, b) { return sira.indexOf(a.deger) - sira.indexOf(b.deger); });
        const secili = f.grup ? f.grup.split('\n') : [];
        const cip = function(ad, adet, aktif, fn) {
            return e('button', { sinif: 'i-grup' + (aktif ? ' aktif' : ''), type: 'button', onclick: fn }, [ad, e('b', { metin: ' ' + adet.toLocaleString('tr-TR') })]);
        };
        const toplam = say.reduce(function(s, x) { return s + x.adet; }, 0);
        return e('div', { sinif: 'i-gruplar', 'aria-label': 'Tebligat grupları' }, [cip('Tümü', toplam, !secili.length, function() { f.grup = ''; yenile(); })]
            .concat(liste.map(function(x) {
                return cip(x.etiket || x.deger, x.adet, secili.indexOf(x.deger) >= 0, function() { f.grup = secili.length === 1 && secili[0] === x.deger ? '' : x.deger; yenile(); });
            })));
    }
    function tebFiltreBos() {
        const f = { q: '', durum: 'acik', acilis_bas: '', acilis_son: '', evrak_bas: '', evrak_son: '', islem_bas: '', islem_son: '',
                    sirala: '', yon: 'artan', sayfa: 1 };
        TEB_SUZGEC.forEach(function(z) { f[z.k] = ''; });
        return f;
    }
    d.teb = { filtre: tebFiltreBos(), liste: null };
    function tebSorgusu(sayfasiz) {
        const f = d.teb.filtre, s = {};
        ['q', 'durum', 'acilis_bas', 'acilis_son', 'evrak_bas', 'evrak_son', 'islem_bas', 'islem_son', 'sirala', 'yon'].forEach(function(k) { if (f[k]) s[k] = f[k]; });
        TEB_SUZGEC.forEach(function(z) { if (f[z.k]) s[z.k] = f[z.k]; });
        if (!sayfasiz) { s.sayfa = String(f.sayfa); s.boyut = '100'; }
        if (d.secListe) s.liste = String(d.secListe);
        return new URLSearchParams(s).toString();
    }
    let tebAraZaman = null;
    function tebCiz() {
        bos(govde);
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const f = d.teb.filtre, l = d.teb.liste;
        const yenile = function() { f.sayfa = 1; yukle(); };
        const ara = e('input', { type: 'search', placeholder: 'Dosya no, daire, borçlu / muhatap, alacaklı ya da barkod ara', value: f.q,
            oninput: function() { clearTimeout(tebAraZaman); tebAraZaman = setTimeout(function() { f.q = ara.value; yenile(); }, 300); } });
        const durumSec = e('select', { 'aria-label': 'Dosya durumu', title: 'UYAP\'taki dosya durumu' },
            DURUMLAR.map(function(x) { const o = e('option', { value: x[0], metin: x[1] }); if (f.durum === x[0]) o.selected = true; return o; }));
        durumSec.addEventListener('change', function() { f.durum = durumSec.value; yenile(); });
        const aralik = function(k, ad) {
            const kutu = function(uc, b) {
                const t = e('input', { type: 'date', value: f[k + uc], title: ad + ': ' + b, 'aria-label': ad + ': ' + b });
                t.addEventListener('change', function() { if (!tarihTamMi(t.value)) return; f[k + uc] = t.value; yenile(); });
                return t;
            };
            return e('label', { sinif: 'i-onay', title: ad + ' aralığı (iki gün dahil)' }, [ad, kutu('_bas', 'başlangıç'), '–', kutu('_son', 'bitiş')]);
        };
        const excel = e('button', { sinif: 'i-d', type: 'button', metin: 'Excel\'e aktar', title: 'Süzgeçteki listenin tamamı (bütün sayfalar, ekrandaki sırayla), her tebligat bir satır; dosya bu cihaza iner. UYAP\'a istek atmaz.',
            onclick: function() { tebExcel(excel); } });
        const turEs = e('button', { sinif: 'i-d', type: 'button', metin: 'Tanınmayan türler…',
            title: 'Zarfta yazan türü program tanıyamadıysa hangi tür olduğunu bir kez siz seçersiniz; sonraki tebligatlarda kendiliğinden uygulanır. Süzgeçten bağımsızdır, bütün kayıtlara işler; UYAP\'a istek atmaz.',
            onclick: function() { turEslestirAc(); } });
        const planAcik = tebPlanGecerli();
        ana.appendChild(e('div', { sinif: 'i-arac' }, [ara, mAracDugmesi(ana), mEk(durumSec), e('div', { sinif: 'i-bosluk' }), gtDugme(), mEk(excel), mEk(turEs)]));
        ana.appendChild(e('div', { sinif: 'i-arac m-ek' }, [aralik('acilis', 'Açılış'), aralik('evrak', 'Evrak tarihi'), aralik('islem', 'Tebliğ / iade tarihi')]));
        if (planAcik) ana.appendChild(tebPlanKutusu(d.tebPlan));
        if (gtGorunsun()) ana.appendChild(gtPaneli());
        if (f.q && document.activeElement !== ara) setTimeout(function() { ara.focus(); ara.setSelectionRange(ara.value.length, ara.value.length); }, 0);
        seciliCiz(ana);
        if (dar()) ana.appendChild(e('div', { sinif: 'i-suzgecler m-ek' }, TEB_SUZGEC.map(function(z) { return suzgecKutusu(z, true); })));
        const gc = tebGrupCubugu(l, f, yenile);
        if (gc) ana.appendChild(gc);
        ana.appendChild(tebSecimCubugu(l));
        const baslik = function(c) {
            const z = c.k && TEB_SUZGEC.find(function(x) { return x.k === c.k; });
            const ok = f.sirala === c.s ? (f.yon === 'azalan' ? ' ▼' : ' ▲') : '';
            const ad = e('span', { sinif: 'i-sirala', role: 'button', tabindex: '0', title: 'Sıralamak için tıklayın (dosyanın tebligatları bölünmez)', metin: c.ad + ok,
                onclick: function() {
                    if (f.sirala === c.s) f.yon = f.yon === 'azalan' ? 'artan' : 'azalan'; else { f.sirala = c.s; f.yon = 'artan'; }
                    yenile();
                } });
            // Süzgeci olmayan tarih sütunları: başlık altında sıralama seçimi (1.12.2026; başlığa tıklamak fark edilmiyordu).
            let sir = null;
            if (!z && !dar() && (c.s === 'evrak' || c.s === 'islem')) {
                sir = e('select', { sinif: 'i-sir-sec', 'aria-label': c.ad + ' sıralaması', title: c.ad + ' sütununa göre sırala (dosyanın tebligatları bölünmez)' },
                    [['', 'Sırala'], ['artan', 'Eskiden yeniye'], ['azalan', 'Yeniden eskiye']].map(function(x) {
                        const o = e('option', { value: x[0], metin: x[1] });
                        if (f.sirala === c.s ? f.yon === x[0] : !x[0]) o.selected = true;
                        return o;
                    }));
                sir.addEventListener('click', function(ev) { ev.stopPropagation(); });
                sir.addEventListener('change', function() {
                    if (sir.value) { f.sirala = c.s; f.yon = sir.value; } else if (f.sirala === c.s) { f.sirala = ''; f.yon = 'artan'; }
                    yenile();
                });
            }
            return e('th', { sinif: z ? 'suz suz-' + z.k : (sir ? 'suz' : '') }, [ad, z && !dar() ? suzgecKutusu(z, false) : sir]);
        };
        const tablo = e('table', { sinif: 'liste teb' }, [e('thead', {}, [e('tr', {}, [e('th', {})].concat(TEB_SUTUN.map(baslik)))])]);
        if (!l || !l.satirlar.length) {
            // Süzgeç varsa onu kaldırmayı, yoksa tebligatın nereden alınacağını söyler (bu sekmenin toplu işlemi yalnız
            // listede tebligatı görünen dosyalara gider; hiç alınmamış dosyalar Dosya Listesi'nden alınır).
            const suzgecli = !!(f.q || f.acilis_bas || f.acilis_son || f.evrak_bas || f.evrak_son || f.islem_bas || f.islem_son
                || TEB_SUZGEC.some(function(z) { return f[z.k]; }));
            tablo.appendChild(e('tbody', {}, [e('tr', {}, [e('td', { colspan: String(TEB_SUTUN.length + 1), sinif: 'silik', stil: 'text-align:center;padding:22px' },
                !l ? ['Yükleniyor…'] : suzgecli ? ['Bu süzgece uyan tebligat yok. ',
                    e('button', { sinif: 'i-dahasi', type: 'button', metin: 'Süzgeçleri kaldır',
                        onclick: function() { const yeni = tebFiltreBos(); yeni.durum = f.durum; d.teb.filtre = yeni; kutuBirak(); yukle(); } })]
                : ['Bu dosyalarda kayıtlı tebligat yok. Tebligatı hiç alınmamış dosyalar için: Dosya Listesi sekmesi → "UYAP\'tan al: Tebligatlar…".'])])]));
            ana.appendChild(tabloKutusu(tablo, 'tebligat'));
        } else {
            // Ardışık aynı dosyanın satırları bir grup (tbody): dosya bilgileri ilk satırdan sonra soluk.
            let grup = null, onceki = null;
            l.satirlar.forEach(function(t) {
                if (t.dosya !== onceki) {
                    grup = e('tbody', { sinif: 'tik teb-dosya' + (d.secili && d.secili.id === t.dosya ? ' sec' : ''), onclick: (function(id) { return function() { dosyaAc(id); }; })(t.dosya) });
                    tablo.appendChild(grup);
                }
                const ilk = t.dosya !== onceki;
                onceki = t.dosya;
                const kutu = e('input', { type: 'checkbox', sinif: 'i-dosya-sec', 'data-dosya': String(t.dosya), checked: d.secim.has(t.dosya),
                    'aria-label': 'Dosyayı seç: ' + t.birim + ' ' + t.dosya_no, onclick: function(ev) { ev.stopPropagation(); } });
                kutu.addEventListener('change', function() { if (kutu.checked) d.secim.add(t.dosya); else d.secim.delete(t.dosya); secimYaz(); });
                grup.appendChild(e('tr', { sinif: ilk ? '' : 'ek' }, [e('td', {}, [kutu])].concat(TEB_SUTUN.map(function(c) {
                    const ic = c.h(t);
                    return e('td', { sinif: !ilk && c.tekrar ? 'tekrar' : '' }, Array.isArray(ic) ? ic : [ic == null ? '' : ic]);
                }))));
            });
            ana.appendChild(tabloKutusu(tablo, 'tebligat'));
            const son = Math.max(1, Math.ceil(l.toplam / l.boyut));
            const git = function(n) { return function() { f.sayfa = n; yukle(); }; };
            ana.appendChild(e('div', { sinif: 'i-sayfa' }, [
                e('span', { metin: l.toplam + ' tebligat (' + l.dosya_sayisi + ' dosya) · ' + ((l.sayfa - 1) * l.boyut + 1) + '–' + Math.min(l.toplam, l.sayfa * l.boyut) + ' gösteriliyor' }),
                son > 1 ? e('span', {}, [
                    e('button', { sinif: 'i-d kucuk', metin: '‹ Önceki', disabled: l.sayfa <= 1, onclick: git(l.sayfa - 1) }), ' ', l.sayfa + ' / ' + son, ' ',
                    e('button', { sinif: 'i-d kucuk', metin: 'Sonraki ›', disabled: l.sayfa >= son, onclick: git(l.sayfa + 1) })
                ]) : null
            ]));
        }
        ana.addEventListener('scroll', acilirKaydir);
        if (d.kutu) {
            const kutu = kok.querySelector('.i-kutu-s[data-k="' + d.kutu + '"] input');
            if (kutu) { kutu.focus(); kutu.setSelectionRange(kutu.value.length, kutu.value.length); acilirCiz(); }
            else acilirKapat();
        }
        if (d.secili) panelCiz();
    }
    function tebSecimCubugu(l) {
        const toplam = l ? l.dosya_sayisi : 0;
        const tumu = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Süzgeçteki ' + sayi(toplam) + ' dosyayı seç', disabled: !toplam,
            title: 'Süzgeçteki bütün tebligatların dosyalarını seçer (bütün sayfalar); önceki seçime eklenir',
            onclick: async function() {
                tumu.disabled = true;
                try { (await istek('tebligat_dosya_kimlikleri?' + tebSorgusu(true))).forEach(function(x) { d.secim.add(x); }); secimYaz(); }
                catch (x) { bildir(x.message, 'hata'); }
                tumu.disabled = false;
            } });
        return e('div', { sinif: 'i-secim', stil: 'display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:6px 0' }, [
            tumu,
            e('button', { sinif: 'i-d kucuk i-secim-birak', type: 'button', metin: 'Seçimi kaldır', disabled: !d.secim.size,
                title: 'Seçili dosyaların hepsini bırakır (Süreçler sekmesinde seçilenler dahil)', onclick: function() { d.secim.clear(); secimYaz(); } }),
            e('span', { sinif: 'i-secim-sayi alt', metin: d.secim.size ? d.secim.size + ' dosya seçili' : 'Seçili dosya yok' }),
            e('span', { sinif: 'alt', title: 'Seçim varsa "Tebligatları UYAP\'tan al…" yalnız seçili dosyalara, yoksa süzgeçteki dosyalara işler. Seçim süzgeç değişse de korunur.',
                metin: d.secim.size ? '· "Tebligatları UYAP\'tan al…" yalnız seçili dosyalara işler.' : '· Seçim yoksa "Tebligatları UYAP\'tan al…" süzgeçteki dosyalara işler.' })
        ]);
    }
    // ── "Tebligatları UYAP'tan al…": önce plan (kapsam, istek sayısı, süre), sonra "Başlat" ──
    // Tebligatlar sekmesinde kapsam: seçim varsa seçili dosyalar, yoksa süzgeçteki tebligatların dosyaları. Dosya
    // Listesi'nde: süzgeçteki dosyalar (tebligatı hiç alınmamış dosyalara yalnız oradan ulaşılır). Süzgeç dışına istek
    // gitmez (kullanıcı kuralı 23.11.2026). Tahmin sunucudan (`tebligat_istek`, yalnız veritabanı); eski program
    // sürümünde uç yoksa alt sınır burada hesaplanır. Kapsam değişince (süzgeç, seçim, liste) kutu kapanır.
    function tebPlanImzasi() {
        const kapsam = d.sekme === 'dosyalar' ? dlSorgusu(true) : d.secim.size ? 'secim:' + d.secim.size : d.sekme === 'haciz' ? hzSorgusu(true) : tebSorgusu(true);
        return d.sekme + '|' + (d.secListe || '') + '|' + kapsam;
    }
    function tebPlanGecerli() {
        const p = d.tebPlan;
        if (p && (p.sekme !== d.sekme || p.imza !== tebPlanImzasi() || gtSuruyor())) d.tebPlan = null;
        return !!d.tebPlan;
    }
    let tebPlanAciliyor = false, tebPlanIstenen = null;
    function tebPlanAc() { return planAc('tebligat'); }
    // "Haciz durumu…" (29.11.2026): aynı kutu düzeni; tahmin `haciz_istek` ucundan (tebligat tahmini + okunacak belgeler).
    function hacizPlanAc() { return planAc('haciz'); }
    async function planAc(is) {
        if (gtSuruyor()) { d.gtAcik = true; gtCiz(); gtYokla(true); return; }
        if (d.tebPlan) {
            // Aynı işin düğmesi kutuyu kapatır; öteki işin düğmesi kutuyu o işe çevirir.
            const ayni = (d.tebPlan.is || 'tebligat') === is;
            d.tebPlan = null;
            if (ayni) { aktifCiz(); return; }
        }
        // Kimlikler bir kez istenir (çift tıklama); beklenirken öteki işin düğmesine basıldıysa kutu SON istenen iş için açılır.
        tebPlanIstenen = is;
        if (tebPlanAciliyor) return;
        tebPlanAciliyor = true;
        // Kapsam ile imza AYNI anda alınır: kimlikler gelirken seçim / süzgeç / sekme değişirse kutu eski kapsamla açılmaz.
        const sekme = d.sekme, imza = tebPlanImzasi();
        let k;
        try {
            if (sekme === 'dosyalar') {
                const l = seciliListe();
                k = { secim: false, ek: l ? ' ("' + l.ad + '" listesi içinde)' : '', idler: await istek('dosyalar_kimlikleri?' + dlSorgusu(true) + '&mod=') };
            } else if (sekme === 'haciz') {
                // Haciz sekmesi: seçim varsa seçili dosyalar, yoksa süzgeçteki satırların dosyaları (bütün sayfalar).
                const l = seciliListe();
                k = d.secim.size ? { secim: true, ek: '', idler: Array.from(d.secim) }
                                 : { secim: false, ek: l ? ' ("' + l.ad + '" listesi içinde)' : '', idler: await istek('haciz_dosya_kimlikleri?' + hzSorgusu(true)) };
            } else {
                k = await gtKapsamIdleri();
            }
            // Liste seçiliyken (06.12.2026, kullanıcı: "o sekmenin teması olan bilgileri o sekmeden bir buton ile seçili
            // listede uygulanması lazım"): sekmede satırı olmayan dosyalar da (tebligatı / haczi henüz alınmamış) işlenebilsin.
            // Kapsam seçilir: listedeki bütün açık, işlemdeki dosyalar (varsayılan) ya da yalnız bu sekmenin süzgecindekiler.
            const l = seciliListe();
            if (l && !k.secim && (sekme === 'tebligat' || sekme === 'haciz')) {
                const listeIdler = await istek('dosyalar_kimlikleri?durum=acik&buro=aktif&liste=' + encodeURIComponent(String(d.secListe)) + '&mod=');
                k = { secim: false, ek: k.ek, liste: l.ad, kapsam: 'liste', suzIdler: k.idler, listeIdler: listeIdler, idler: listeIdler };
            }
        } catch (x) { bildir(x.message, 'hata'); return; }
        finally { tebPlanAciliyor = false; }
        if (d.sekme !== sekme || tebPlanImzasi() !== imza || gtSuruyor()) return;
        if (sekme === 'dosyalar') d.dl.onay = null;
        const p = d.tebPlan = { is: tebPlanIstenen || is, sekme: sekme, imza: imza, secim: k.secim, ek: k.ek, idler: k.idler, t: null,
            liste: k.liste, kapsam: k.kapsam, suzIdler: k.suzIdler, listeIdler: k.listeIdler };
        aktifCiz();
        if (!k.idler.length) return;
        await planTahminAl(p);
    }
    // Tahmin (yalnız veritabanı; UYAP'a gitmez). Gelince kutu yerinde yenilenir (liste yeniden çizilmez).
    async function planTahminAl(p) {
        const haciz = p.is === 'haciz';
        // Haciz tahmini iki seçeneğe bağlıdır (banka cevapları, konu belgeleri); imza yarış denetimi içindir.
        const secenekImzasi = function() { return haciz ? (d.gtForm.banka_cevabi ? 'b' : '') + (d.gtForm.konu ? 'k' : '') + (d.gtForm.kesinlesme ? 'd' : '') : ''; };
        const secenek = secenekImzasi();
        const yerindeCiz = function() {
            const eski = kok && kok.querySelector('.teb-plan');
            if (d.tebPlan !== p || !eski) return;
            // Odak kutudaki bir seçenekteyse (işaret kutusu) yeniden çizimden sonra aynı seçeneğe geri verilir.
            const aktif = document.activeElement;
            const odak = aktif && eski.contains(aktif) ? aktif.getAttribute('data-secenek') : null;
            const yeni = tebPlanKutusu(p);
            eski.replaceWith(yeni);
            const hedef = odak && yeni.querySelector('input[data-secenek="' + odak + '"]');
            if (hedef) hedef.focus();
        };
        if (p.t) { p.t = null; yerindeCiz(); }       // seçenek değişti: "hesaplanıyor…"
        let t;
        try {
            t = haciz ? await istek('haciz_istek', { dosyalar: p.idler, banka_cevabi: !!d.gtForm.banka_cevabi, konu: !!d.gtForm.konu, kesinlesme: !!d.gtForm.kesinlesme })
                      : await istek('tebligat_istek', { dosyalar: p.idler });
        } catch (x) { t = { yok: true, hata: x.message, eski: /Böyle bir uç yok/.test(x.message) }; }
        // Yanıt beklenirken kutu kapandıysa ya da seçenek yeniden değiştiyse bu yanıt kullanılmaz (yenisi istenmiştir).
        if (d.tebPlan !== p || secenek !== secenekImzasi()) return;
        p.t = t;
        p.avukat = await avukatDagilimMetni(p.idler, false);
        if (d.tebPlan !== p) return;
        yerindeCiz();
    }
    function tebPlanKutusu(p) {
        if (p.is === 'haciz') return hacizPlanKutusu(p);
        const n = p.idler.length, t = p.t;
        const kapat = function() { d.tebPlan = null; aktifCiz(); };
        const kutu = e('div', { sinif: 'sg-kutu teb-plan', role: 'region', 'aria-label': 'Tebligatları UYAP\'tan al' });
        kutu.appendChild(e('div', { stil: 'font-weight:600;margin-bottom:6px', metin: 'Tebligatları UYAP\'tan al — ' + kapsamMetni(p) }));
        const ksec = planKapsamSecici(p); if (ksec) kutu.appendChild(ksec);
        if (p.avukat) kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: p.avukat }));
        if (!n) {
            kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)',
                metin: d.sekme === 'tebligat'
                    ? 'Seçili ya da süzgeçte dosya yok; UYAP\'a istek gitmeyecek. Tebligatı hiç alınmamış dosyalar için: Dosya Listesi sekmesi → "UYAP\'tan al: Tebligatlar…".'
                    : 'Süzgeçte dosya yok; UYAP\'a istek gitmeyecek.' }));
            kutu.appendChild(e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d', type: 'button', metin: 'Kapat', onclick: kapat })]));
            return kutu;
        }
        kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)',
            metin: 'Her dosyanın evrak listesi ve yeni tebligat belgeleri alınır: barkod, tebligat türü, muhatap, mazbata. Barkodu bilinen belge yeniden indirilmez.' }));
        // Tahmin: sunucudan gelmediyse (eski program sürümü) alt sınır = dosya başına evrak listesi 1 + dosyayı bulma 1.
        const hazir = t && !t.yok;
        const dosya = hazir ? t.dosya : n;
        const istekSayisi = hazir ? t.istek : n * 2, sure = hazir ? t.sure_sn : n * 2 * 3 + Math.floor(n / 50) * 60;
        const ptt = hazir ? t.ptt : null;
        if (!t) {
            kutu.appendChild(e('div', { sinif: 'i-gt-not', role: 'status', metin: 'İstek sayısı hesaplanıyor…' }));
        } else {
            kutu.appendChild(e('div', { sinif: 'i-gt-not teb-plan-tahmin', stil: 'color:var(--i-yazi)',
                metin: 'UYAP\'a en az ' + sayi(istekSayisi) + ' istek gider: dosya başına evrak listesi (' + sayi(dosya) + ') ve dosyaları UYAP\'ta bulmak ('
                    + sayi(istekSayisi - dosya) + (hazir ? bulmaEki(t) : '') + '). Yeni her tebligat belgesi için 2 istek daha gider (hazırlık + belge). Süre: '
                    + (sure < 60 ? '1 dakikadan az' : 'en az ' + sureYazisi(sure).replace('≈ ', '')) + ' (istekler arası 3–4 sn, her 50 dosyada 1 dk ara).' }));
            if (hazir && t.atlanan) kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: sayi(t.atlanan) + ' dosya icra dosyası olmadığı için işlenmez.' }));
        }
        const pttK = e('input', { type: 'checkbox', 'aria-label': 'Barkodları PTT\'de de sorgula' });
        pttK.checked = !!d.gtForm.ptt;
        pttK.addEventListener('change', function() { d.gtForm.ptt = pttK.checked; });
        kutu.appendChild(e('label', { sinif: 'i-gt-not', stil: 'display:flex;gap:6px;align-items:flex-start;cursor:pointer;margin-top:6px;color:var(--i-yazi)' }, [pttK,
            'Barkodları PTT\'de de sorgula: teslim / iade durumu ve tarihi alınır. UYAP\'a istek değildir; barkod başına ≈ 10 sn sürer'
                + (ptt == null ? '.' : ptt ? ' (bugün sonucu belli olmayan ' + sayi(ptt) + ' barkod: ' + sureYazisi(t.ptt_sure_sn) + '; yeni tebligatlar eklenir).'
                                             : ' (bugün sonucu belli olmayan kayıtlı barkod yok; yalnız yeni tebligatlar sorgulanır).')]));
        if (p.secim) kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'Seçim süzgeçten bağımsızdır: seçili dosyalar şu an listede görünmese de işlenir. Vazgeçmek için tablonun üstündeki "Seçimi kaldır".' }));
        else if (d.sekme === 'tebligat' && p.kapsam !== 'liste') kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'Bu sekmeden yalnız listede tebligatı görünen dosyalar işlenir. Tebligatı hiç alınmamış dosyalar için: Dosya Listesi sekmesi → "UYAP\'tan al: Tebligatlar…".' }));
        kutu.appendChild(e('div', { sinif: 'i-gt-not', metin: 'İstekler ofis bilgisayarından sırayla gider; bu sayfayı kapatsanız da işlem sürer.' }));
        if (mesaiMi()) kutu.appendChild(e('div', { sinif: 'i-gt-uyari', role: 'note', metin: MESAI_UYARISI }));
        const baslat = e('button', { sinif: 'i-d ana', type: 'button', metin: 'Başlat (' + sayi(dosya) + ' dosya)', disabled: !t || !dosya });
        baslat.addEventListener('click', function() { tebBaslat('tebligat', baslat); });
        const yalnizPtt = e('button', { sinif: 'i-d', type: 'button', metin: 'Yalnız PTT\'de sorgula' + (ptt != null ? ' (' + sayi(ptt) + ' barkod)' : ''), disabled: !t || ptt === 0,
            title: 'UYAP\'a gidilmez: bu dosyaların kayıtlı barkodlarından teslim / iade sonucu henüz belli olmayanlar PTT\'de sorgulanır.' });
        yalnizPtt.addEventListener('click', function() { tebBaslat('ptt', yalnizPtt); });
        kutu.appendChild(e('div', { sinif: 'i-eylem' }, [baslat, yalnizPtt, e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: kapat })]));
        return kutu;
    }
    // ── "Haciz durumunu UYAP'tan al": evrak listesi (tebligatlarla ortak) + haciz zincirinin gerektirdiği belgeler ──
    // Kutu, başlamadan önce kaç istek gideceğini ve hangi belgelerin okunacağını söyler (sunucu, kayıtlı evrak listelerinden
    // hesaplar). Banka cevapları büyük belgelerdir: yalnız kullanıcı isterse okunur; kutu işaretlenince tahmin yenilenir.
    function hacizPlanKutusu(p) {
        const n = p.idler.length, t = p.t;
        const kapat = function() { d.tebPlan = null; aktifCiz(); };
        const not = function(metin, koyu) { return e('div', { sinif: 'i-gt-not', stil: koyu ? 'color:var(--i-yazi)' : null, metin: metin }); };
        // Taleplerim'de aynı iş "Talep sonuçlarını UYAP'tan al" adıyla açılır (10.12.2026, kullanıcı: "Haciz durumu" adı
        // kafa karıştırıcı; amaç süzülen dosyalarda talep sonuçlarını görmek). Tensipler aynı evrak listesinden gelir.
        const talepte = d.hz && d.hz.gorunum === 'talep';
        const baslik = talepte ? 'Talep sonuçlarını UYAP\'tan al' : 'Haciz durumunu UYAP\'tan al';
        const kutu = e('div', { sinif: 'sg-kutu teb-plan hz-plan', role: 'region', 'aria-label': baslik });
        kutu.appendChild(e('div', { stil: 'font-weight:600;margin-bottom:6px', metin: baslik + ' — ' + kapsamMetni(p) }));
        if (talepte) kutu.appendChild(not('Talebin sonucu (kabul, ret, kısmen kabul) tensip zaptıyla gelir ve evrak listesinde yazar: her dosyanın evrak listesi alınınca Taleplerim güncellenir.', true));
        const ksec = planKapsamSecici(p); if (ksec) kutu.appendChild(ksec);
        if (p.avukat) kutu.appendChild(e('div', { sinif: 'i-gt-not', stil: 'color:var(--i-yazi)', metin: p.avukat }));
        if (!n) {
            kutu.appendChild(not('Süzgeçte dosya yok; UYAP\'a istek gitmeyecek.', true));
            kutu.appendChild(e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d', type: 'button', metin: 'Kapat', onclick: kapat })]));
            return kutu;
        }
        kutu.appendChild(not('Her dosyanın evrak listesi bir kez alınır; aynı listeyle tebligatlar ve haciz adımları (talep → karar → işlem → cevap) güncellenir. '
            + 'Haczin uygulanıp uygulanmadığını anlamak için gereken belgeler okunur: haciz talebi, ret / kısmen kabul ya da çok kalemli tensip, araç mahrumiyet evrakı, tapu cevabı. Okunan belge yeniden indirilmez.', true));
        const hazir = t && !t.yok;
        if (!t) {
            kutu.appendChild(e('div', { sinif: 'i-gt-not', role: 'status', 'aria-live': 'polite', metin: 'İstek sayısı hesaplanıyor…' }));
        } else if (t.yok && t.eski) {
            // Eski program sürümü (tahmin ucu yok): iş bu sürümde başlatılamaz.
            kutu.appendChild(e('div', { sinif: 'i-gt-uyari teb-plan-tahmin', role: 'note',
                metin: 'Bu işlem programın yeni sürümüyle gelir; program güncellendikten sonra kullanılabilir.' }));
        } else if (t.yok) {
            // Geçici hata (veritabanı hazır değil, ağ): neden yazılır, yeniden denenebilir.
            kutu.appendChild(e('div', { sinif: 'i-gt-uyari teb-plan-tahmin', role: 'alert', metin: 'İstek sayısı hesaplanamadı: ' + (t.hata || 'bilinmeyen hata') }));
            kutu.appendChild(e('div', { sinif: 'i-eylem' }, [e('button', { sinif: 'i-d', type: 'button', metin: 'Yeniden dene', 'data-secenek': 'yeniden',
                onclick: function() { planTahminAl(p); } })]));
        } else {
            // Kullanıcı kararları 29.11.2026: kesinleşmediği bilinen, itirazlı / durdurulmuş ya da pasif dosyaya istek atılmaz
            // (dosyalar listelerde görünmeyi sürdürür); belge tahmini kesinleşmiş dosyalar içindir. Kesinleşmesi belirsiz
            // dosyalarda iş, dosyayı UYAP'tan alırken kesinleşmeyi kendiliğinden denetler (seçenek kapatılabilir).
            const kd = t.kapsam_disi || {}, denetlenecek = t.denetlenecek || 0, islenecek = t.islenecek != null ? t.islenecek : t.dosya;
            const istekYok = (kd.toplam || 0) - denetlenecek;
            if (istekYok > 0) {
                const parca = [];
                if (kd.kesinlesmemis - denetlenecek > 0) parca.push('kesinleşmemiş ' + sayi(kd.kesinlesmemis - denetlenecek));
                if (kd.durmus) parca.push('itirazlı / durdurulmuş ' + sayi(kd.durmus));
                if (kd.diger) parca.push('diğer ' + sayi(kd.diger));
                kutu.appendChild(e('div', { sinif: 'i-gt-not hz-kapsam' + (islenecek ? '' : ' teb-plan-tahmin'), role: islenecek ? 'note' : 'status', stil: 'color:var(--i-yazi)',
                    metin: (islenecek ? 'Seçilen ' + sayi(t.secilen) + ' dosyadan ' + sayi(istekYok) + ' tanesine istek atılmaz'
                                      : 'Seçilen ' + sayi(t.secilen) + ' dosyanın hiçbirine istek atılmaz')
                        + ' (' + parca.join(', ') + ').' + (islenecek ? '' : ' UYAP\'a istek gitmeyecek.')
                        + ' Bu dosyalar listelerde görünmeyi sürdürür.' }));
            }
            if (islenecek || !kd.toplam) hacizTahminSatirlari(kutu, t, not);
        }
        const etiketStili = 'display:flex;gap:6px;align-items:flex-start;cursor:pointer;margin-top:6px;color:var(--i-yazi)';
        hacizPlanSecenekleri(kutu, p, t, hazir, etiketStili, not);
        return hacizPlanDugmeleri(kutu, p, t, hazir, n, kapat, not);
    }
    // Dosyaları UYAP'ta bulmanın yolu (1.12.2026): günün dosya listesi varsa kimlikler oradan gelir, liste yeniden istenmez.
    function bulmaEki(t) {
        if (t.gunluk_liste) return ', kimlikler bugünkü dosya listesinden (' + t.gunluk_liste + '); yalnız listede olmayan dosyalar tek tek aranır';
        return t.liste_ile ? ', açık dosyalar listelenerek' : '';
    }
    function hacizTahminSatirlari(kutu, t, not) {
            const ek = t.hazirlik + t.belge, sure = t.sure_sn;
            kutu.appendChild(e('div', { sinif: 'i-gt-not teb-plan-tahmin', role: 'status', 'aria-live': 'polite', stil: 'color:var(--i-yazi)',
                metin: 'UYAP\'a en az ' + sayi(t.istek) + ' istek gider: dosyaları UYAP\'ta bulmak (' + sayi(t.bulma) + bulmaEki(t)
                    + ')' + (t.denetlenecek ? ', ' + sayi(t.denetlenecek) + ' dosyada kesinleşme denetimi' : '')
                    + (t.dosya || !t.denetlenecek ? ', dosya başına evrak listesi (' + sayi(t.dosya) + ')' : '')
                    + (ek ? ', belge okunacak ' + sayi(t.hazirlik) + ' dosyada birer hazırlık isteği ve ' + sayi(t.belge) + ' belge' : '')
                    + '. Süre: ' + (sure < 60 ? '1 dakikadan az' : 'en az ' + sureYazisi(sure).replace('≈ ', '')) + ' (istekler arası 3–4 sn, her 50 dosyada 1 dk ara).' }));
            kutu.appendChild(not(t.belge
                ? 'Okunacak belgeler: ' + (t.turler || []).map(function(x) { return sayi(x.adet) + ' ' + x.ad; }).join(', ') + '.'
                : 'Kayıtlı evrak listelerine göre okunacak yeni belge yok.', true));
            if (t.listesiz) kutu.appendChild(not(sayi(t.listesiz) + ' dosyanın evrak listesi hiç alınmamış; okunacak belge sayısı liste alınınca belli olur.'));
            if (t.denetlenecek) kutu.appendChild(not('Kesinleşmesi denetlenen dosya kesinleşmiş çıkarsa evrak listesi ve gereken belgeleri de istenir (dosya başına en az 1 istek daha); kesinleşmemiş çıkana başka istek atılmaz.'));
            kutu.appendChild(not('Yeni gelen evrak ve yeni tebligat belgeleri önceden bilinemez; her biri 1–2 istek daha ister.'));
            if (t.atlanan) kutu.appendChild(not(sayi(t.atlanan) + ' dosya icra dosyası olmadığı için işlenmez.'));
    }
    function hacizPlanSecenekleri(kutu, p, t, hazir, etiketStili, not) {
        // Kesinleşme denetimi: yalnız kesinleşmesi belirsiz dosya varsa gösterilir. Varsayılan AÇIK (en az tık): iş kendiliğinden
        // denetler. Tahmin yeniden hesaplanırken de yerinde kalır (yoksa seçenek değişince kutu kaybolur, klavye odağı düşerdi).
        if (hazir) p.kesGoster = !!t.denetlenebilir;
        if (p.kesGoster) {
            const kesK = e('input', { type: 'checkbox', 'aria-label': 'Kesinleşmeyi UYAP\'ta denetle', 'data-secenek': 'kesinlesme' });
            kesK.checked = !!d.gtForm.kesinlesme;
            kesK.addEventListener('change', function() { d.gtForm.kesinlesme = kesK.checked; planTahminAl(p); });
            kutu.appendChild(e('label', { sinif: 'i-gt-not', stil: etiketStili }, [kesK,
                'Kesinleşmesi belirsiz dosyalarda kesinleşmeyi UYAP\'ta denetle' + (hazir ? ' (' + sayi(t.denetlenebilir) + ' dosya)' : '') + ': iş bu dosyaları da UYAP\'tan alır ve kesinleşmeyi orada denetler '
                    + '(dosya başına 1 istek). Kesinleşmiş çıkanın Kesinleştirme sekmesindeki değeri güncellenir ve haciz durumu alınır; ötekine başka istek atılmaz. Kapatırsanız bu dosyalara hiç istek atılmaz.']));
        }
        // Konu belgeleri: portal talebi olmadan konmuş (çoğu eski) hacizlerin yazıları. Haciz bunlarsız da görünür; yalnız
        // neye konduğu (parsel, dosya, işveren) bilinmez. Sayıları çok olduğu için varsayılan kapalı.
        const konuK = e('input', { type: 'checkbox', 'aria-label': 'Talepsiz hacizlerin konusunu da oku', 'data-secenek': 'konu' });
        konuK.checked = !!d.gtForm.konu;
        konuK.addEventListener('change', function() { d.gtForm.konu = konuK.checked; planTahminAl(p); });
        kutu.appendChild(e('label', { sinif: 'i-gt-not', stil: etiketStili }, [konuK,
            'Portal talebi olmadan konmuş hacizlerin konusunu da oku: hangi parsel, hangi dosya, hangi işveren'
                + (hazir ? (t.konu ? ' (okunmamış ' + sayi(t.konu) + ' yazı; her biri 1 istek).' : ' (kayıtlı listelerde okunmamış yazı yok).') : '.')
                + ' Seçilmezse bu hacizler yine görünür, konuları boş kalır.']));
        const bankaK = e('input', { type: 'checkbox', 'aria-label': 'Banka cevaplarını da oku', 'data-secenek': 'banka_cevabi' });
        bankaK.checked = !!d.gtForm.banka_cevabi;
        bankaK.addEventListener('change', function() { d.gtForm.banka_cevabi = bankaK.checked; planTahminAl(p); });
        kutu.appendChild(e('label', { sinif: 'i-gt-not', stil: etiketStili }, [bankaK,
            'Banka cevaplarını da oku: cevaptan "hesap var / yok" sonucu çıkarılır'
                + (hazir ? (t.banka_cevabi ? ' (okunmamış ' + sayi(t.banka_cevabi) + ' cevap; her biri 1 istek, belgeler büyüktür).' : ' (kayıtlı listelerde okunmamış banka cevabı yok).') : '.')
                + ' Seçilmezse yalnız cevabın geldiği görünür.']));
        const pttK = e('input', { type: 'checkbox', 'aria-label': 'Barkodları PTT\'de de sorgula', 'data-secenek': 'ptt' });
        pttK.checked = !!d.gtForm.ptt;
        pttK.addEventListener('change', function() { d.gtForm.ptt = pttK.checked; });
        kutu.appendChild(e('label', { sinif: 'i-gt-not', stil: etiketStili }, [pttK,
            'Barkodları PTT\'de de sorgula: haciz tebligatlarının teslim / iade durumu alınır. UYAP\'a istek değildir; barkod başına ≈ 10 sn sürer'
                + (hazir ? (t.ptt ? ' (bugün sonucu belli olmayan ' + sayi(t.ptt) + ' barkod: ' + sureYazisi(t.ptt_sure_sn) + ').' : ' (bugün sonucu belli olmayan kayıtlı barkod yok).') : '.')]));
    }
    function hacizPlanDugmeleri(kutu, p, t, hazir, n, kapat, not) {
        if (p.secim) kutu.appendChild(not('Seçim süzgeçten bağımsızdır: seçili dosyalar şu an listede görünmese de işlenir.'));
        kutu.appendChild(not('Tebligatlar da bu işte alınır; ayrıca "Tebligatlar…" çalıştırmanız gerekmez. İstekler ofis bilgisayarından sırayla gider; bu sayfayı kapatsanız da işlem sürer.'));
        if (mesaiMi()) kutu.appendChild(e('div', { sinif: 'i-gt-uyari', role: 'note', metin: MESAI_UYARISI }));
        const islenecek = hazir ? (t.islenecek != null ? t.islenecek : t.dosya) : n;
        const baslat = e('button', { sinif: 'i-d ana', type: 'button', metin: 'Başlat (' + sayi(islenecek) + ' dosya)', disabled: !hazir || !islenecek });
        baslat.addEventListener('click', function() { tebBaslat('haciz', baslat); });
        kutu.appendChild(e('div', { sinif: 'i-eylem' }, [baslat, e('button', { sinif: 'i-d', type: 'button', metin: 'Vazgeç', onclick: kapat })]));
        return kutu;
    }
    async function tebBaslat(mod, dugme) {
        const p = d.tebPlan;
        if (!p || !p.idler.length) return;
        dugme.disabled = true;
        const govde = { mod: mod, dosyalar: p.idler, suzgecten: !p.secim };
        if (mod === 'tebligat' || mod === 'haciz') govde.ptt = !!d.gtForm.ptt;
        if (mod === 'haciz') { govde.banka_cevabi = !!d.gtForm.banka_cevabi; govde.konu = !!d.gtForm.konu; govde.kesinlesme = !!d.gtForm.kesinlesme; }
        try {
            d.gt = await gtIstek('', govde);
            d.tebPlan = null;
            d.gtAcik = true;
            aktifCiz();
            gtYokla();
        } catch (x) { bildir(x.message, 'hata'); dugme.disabled = false; }
    }
    async function tebExcel(dugme) {
        dugme.disabled = true;
        try {
            const r = await fetch(UC + 'tebligatlar_excel?' + tebSorgusu(true), { cache: 'no-store', credentials: 'same-origin' });
            if (!r.ok) { let m = 'Excel hazırlanamadı (' + r.status + ').'; try { m = (await r.json()).error || m; } catch (x) {} throw new Error(m); }
            const ad = (/filename="([^"]+)"/.exec(r.headers.get('Content-Disposition') || '') || [])[1] || 'Tebligatlar.xlsx';
            const url = URL.createObjectURL(await r.blob());
            const a = e('a', { href: url, download: ad, 'data-uyap-internal': '1', stil: 'display:none' });
            document.body.appendChild(a); a.click(); a.remove();
            setTimeout(function() { URL.revokeObjectURL(url); }, 30000);
            bildir('Excel indirildi: ' + ad);
        } catch (x) { bildir(x.message, 'hata'); }
        dugme.disabled = false;
    }

    // ── Tanınmayan türler: programın tanımadığı tebligat türü yazılışlarını gruplar hâlinde bir türe bağlar ──
    // Tarih ve yazım farkları aynı grupta. Kaydedince mevcut kayıtlar düzeltilir, borçlular yeniden hesaplanır,
    // sonraki taramalar aynı yazılışı kendiliğinden o türe çevirir; eşleştirilen yazılış bir daha sorulmaz.
    async function turEslestirAc() {
        let v;
        try { v = await istek('tur_eslestirme'); } catch (x) { bildir(x.message, 'hata'); return; }
        const secimler = {};      // anahtar → tür
        const isaretli = new Set();
        const ortu = e('div', { sinif: 'i-ortu', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Türü tanınmayan tebligatlar', tabindex: '-1' });
        const kapat = function() { ortu.remove(); };
        ortu.addEventListener('mousedown', function(ev) { if (ev.target === ortu) kapat(); });
        ortu.addEventListener('keydown', function(ev) {
            if (ev.key !== 'Escape') return;
            ev.stopPropagation();                    // arkadaki dosya paneli de kapanmasın
            if (ev.target === turKutu) return;       // tür kutusunda Esc öneri listesini kapatır
            if (Object.keys(secimler).length) { bildir('Kaydedilmemiş tür seçimleri var: "Kaydet ve uygula" ya da "Kapat" ile çıkın.'); return; }
            kapat();
        });
        const pencere = e('div', { sinif: 'i-pencere' });
        ortu.appendChild(pencere);
        const govdeT = e('tbody');
        const durum = e('span', { sinif: 'alt' });
        const turKutu = e('input', { type: 'text', list: 'cu-tur-secenek', placeholder: 'Tür seçin ya da yeni tür yazın', 'aria-label': 'Atanacak tür', stil: 'width:280px' });
        const veriListesi = e('datalist', { id: 'cu-tur-secenek' }, v.turler.map(function(t) { return e('option', { value: t }); }));
        const ciz = function() {
            bos(govdeT);
            if (!v.gruplar.length) govdeT.appendChild(e('tr', {}, [e('td', { colspan: '7', sinif: 'silik', stil: 'text-align:center;padding:18px', metin: 'Türü tanınmayan tebligat yok.' })]));
            v.gruplar.forEach(function(g) {
                const k = e('input', { type: 'checkbox', checked: isaretli.has(g.anahtar), 'aria-label': 'Grubu seç: ' + g.ornek });
                k.addEventListener('change', function() { if (k.checked) isaretli.add(g.anahtar); else isaretli.delete(g.anahtar); durumYaz2(); });
                govdeT.appendChild(e('tr', {}, [e('td', {}, [k]),
                    e('td', { title: g.yazilislar.map(function(y) { return y.yazilis + ' (' + y.adet + ')'; }).join('\n'), metin: g.ornek }),
                    e('td', { metin: String(g.adet) }), e('td', { metin: String(g.cesit) }), e('td', { metin: g.kaynak }),
                    e('td', { sinif: 'alt', metin: g.ornek_dosya }),
                    e('td', {}, [secimler[g.anahtar] ? e('b', { metin: secimler[g.anahtar] }) : e('span', { sinif: 'silik', metin: '—' })])]));
            });
            durumYaz2();
        };
        const durumYaz2 = function() {
            durum.textContent = v.gruplar.length + ' yazılış grubu · ' + isaretli.size + ' seçili · ' + Object.keys(secimler).length + ' gruba tür verildi';
        };
        const ata = e('button', { sinif: 'i-d', type: 'button', metin: 'Seçili gruplara bu türü ver', onclick: function() {
            const tur = turKutu.value.trim();
            if (!tur) { bildir('Önce bir tür seçin ya da yazın.'); return; }
            if (!isaretli.size) { bildir('Önce listeden grup seçin.'); return; }
            isaretli.forEach(function(a) { secimler[a] = tur; });
            isaretli.clear();
            ciz();
        } });
        const kaydet = e('button', { sinif: 'i-d ana', type: 'button', metin: 'Kaydet ve uygula', onclick: async function() {
            const liste = Object.keys(secimler).map(function(a) { return { anahtar: a, tur: secimler[a] }; });
            if (!liste.length) { bildir('Henüz hiçbir gruba tür verilmedi.'); return; }
            kaydet.disabled = true;
            try {
                const s = await istek('tur_eslestir', { eslesmeler: liste });
                bildir(s.eslesme + ' yazılış kaydedildi; ' + s.degisen + ' tebligatın türü düzeltildi' + (s.guncellenen ? ', ' + s.guncellenen + ' borçlunun durumu güncellendi.' : '.'));
                kapat();
                yukle();
            } catch (x) { bildir(x.message, 'hata'); kaydet.disabled = false; }
        } });
        pencere.appendChild(e('div', { sinif: 'i-gt-ust' }, [e('b', { metin: 'Türü tanınmayan tebligatlar' }), e('div', { sinif: 'i-bosluk' }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kapat', onclick: kapat })]));
        pencere.appendChild(e('p', { sinif: 'alt', stil: 'margin:0 0 8px', metin: 'Zarfın üstünde yazan tür programın tanıdığı türlerden biri değilse burada görünür (tarih ve yazım farkları aynı grupta toplanır). Grupları işaretleyin, türü seçin ya da yeni bir tür adı yazın ve "Seçili gruplara bu türü ver" deyin; bitince "Kaydet ve uygula". Türünü verdiğiniz yazılış bir daha sorulmaz; kayıtlı tebligatlar düzeltilir, borçluların durumu yeniden hesaplanır. UYAP\'a istek atmaz.' }));
        pencere.appendChild(e('div', { sinif: 'i-pencere-ic' }, [e('table', {}, [e('thead', {}, [e('tr', {}, ['', 'En sık yazılış', 'Tebligat', 'Farklı yazılış', 'Kaynak', 'Örnek dosya', 'Verilen tür'].map(function(b) { return e('th', { metin: b }); }))]), govdeT])]));
        pencere.appendChild(e('div', { sinif: 'i-gt-form' }, [turKutu, veriListesi, ata, e('div', { sinif: 'i-bosluk' }), durum, kaydet]));
        kok.appendChild(ortu);
        ciz();
        ortu.focus();
    }

    // ── Kesinleşme süreleri ──
    // Süre takip türü → yolu → şekli ADLARIYLA seçilir (19.11.2026, kullanıcı isteği). Kodlar UYAP'ındır ve yalnız
    // üstündekiyle anlamlıdır (şekil "0" ilamsızda Örnek 7, ilamlıda Örnek 4-5); ekranda gösterilmez. Seçenekler:
    // UYAP takip açılış ekranının listesi + dosyalarda görülen türler (dosya sayılarıyla) — sunucu `agac` olarak verir.
    function sekliKisa(ad) { return String(ad || '').replace(/\s*-\s*Eski\s*No\s*:?\s*[\d-]+\s*$/i, ''); }
    function takipAdi(ad, kod, sekil) { return (sekil ? sekliKisa(ad) : ad) || ('Kod ' + kod + ' (adı bilinmiyor)'); }
    // Bir kuralın / dağılım satırının takip türü yolu: "İlamsız Takip › Genel Haciz Yoluyla Takip › ÖRNEK: 7 …".
    function takipYolu(turu, turuAd, yolu, yoluAd, sekli, sekliAd) {
        if (!turu) return 'Bütün takipler (varsayılan)';
        const p = [takipAdi(turuAd, turu)];
        p.push(yolu ? takipAdi(yoluAd, yolu) : 'bütün yollar');
        if (yolu) p.push(sekli ? takipAdi(sekliAd, sekli, true) : 'bütün şekiller');
        return p.join(' › ');
    }
    let listeZaman = null;
    function takipListesiAl(dugme) {
        return async function() {
            dugme.disabled = true;
            let t;
            try { t = await gtIstek('', { mod: 'takip_listesi' }); }
            catch (x) { bildir(x.message, 'hata'); dugme.disabled = false; return; }
            if (!t || t.mod !== 'takip_listesi') { bildir('Süren bir toplu işlem var; bitince yeniden deneyin.'); dugme.disabled = false; return; }
            dugme.textContent = 'Alınıyor…';
            const bekle = async function() {
                let s;
                try { s = await gtIstek('/' + t.id); }
                catch (x) { bildir(x.message, 'hata'); dugme.disabled = false; dugme.textContent = 'UYAP\'tan takip türü listesini al'; return; }
                if (GT_SON.indexOf(s.durum) < 0) { listeZaman = setTimeout(bekle, 2000); return; }
                bildir(s.mesaj || 'Bitti.', s.durum === 'bitti' ? 'tamam' : s.durum === 'hata' ? 'hata' : undefined);
                if (d.sekme === 'sure') yukle();
            };
            clearTimeout(listeZaman);
            listeZaman = setTimeout(bekle, 1500);
        };
    }
    function sureCiz(v) {
        bos(govde);
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const agac = v.agac || [];
        const listeAl = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'UYAP\'tan takip türü listesini al',
            title: 'UYAP takip açılış ekranındaki takip türü, yolu ve şekli listesini alır (birkaç on istek, ofis bilgisayarından)' });
        listeAl.addEventListener('click', takipListesiAl(listeAl));
        const kutu = e('div', { sinif: 'i-kutu' }, [e('h3', { metin: 'Kesinleşme süreleri' }),
            e('p', { metin: 'Kesinleşme süresi, icra işleminin yapılabileceği gündür: itiraz süresi ile ödeme süresinden uzun olanı (ör. kambiyo: 5 gün itiraz, 10 gün ödeme → 10 gün; kira ödeme emri → 30 gün). Süre boşsa o türde kesinleşme yoktur.' }),
            e('p', { metin: 'Hazır süreler programla gelir. Değiştirdiğiniz süreye program dokunmaz; "Varsayılana dön" ile geri alınır. Bir dosyaya en özel uyan süre uygulanır; takip türü henüz alınmamış dosyalara varsayılan uygulanır.' }),
            e('p', { metin: '"İtiraz takibi durdurmaz" türlerde (ilamlı takip, kambiyo haciz yolu) elle işaretlenen itiraz kesinleşmeyi durdurmaz; UYAP\'ta "Durdurulmuş" görünen dosya her türde durur. Süre değişince bütün borçlular yeniden hesaplanır (UYAP\'a istek atmaz).' }),
            e('div', { sinif: 'i-eylem', stil: 'margin:0 0 6px' }, [listeAl, e('span', { sinif: 'alt', metin: v.liste_zamani
                ? 'UYAP listesi ' + gunMetni(v.liste_zamani) + v.liste_zamani.slice(10) + ' tarihinde alındı.'
                : 'UYAP\'ın takip türü listesi henüz alınmadı; açılır listelerde yalnız dosyalarınızda görülen türler var.' })])]);
        ana.appendChild(kutu);
        let duzenlenen = null;
        const form = e('div');
        function formCiz(k) {
            bos(form);
            duzenlenen = k ? k.id : null;
            const sec = { tur: (k && k.takibin_turu) || '', yol: (k && k.takibin_yolu) || '', sek: (k && k.takibin_sekli) || '' };
            let adElle = !!(k && k.ad);
            const turSec = e('select', { 'aria-label': 'Takip türü', stil: 'max-width:240px' });
            const yolSec = e('select', { 'aria-label': 'Takip yolu', stil: 'max-width:300px' });
            const sekSec = e('select', { 'aria-label': 'Takip şekli', stil: 'max-width:420px' });
            const ad = e('input', { type: 'text', placeholder: 'Ad', value: (k && k.ad) || '', stil: 'width:260px', 'aria-label': 'Kuralın adı' });
            ad.addEventListener('input', function() { adElle = !!ad.value.trim(); });
            const gun = e('input', { type: 'number', min: '1', max: '365', placeholder: 'Kesinleşme günü (boş: yok)', value: k && k.gun != null ? String(k.gun) : '', stil: 'width:190px', 'aria-label': 'Kesinleşme süresi (gün)', title: 'İtiraz ve ödeme sürelerinden uzun olanı' });
            const itirazGun = e('input', { type: 'number', min: '1', max: '365', placeholder: 'İtiraz günü', value: k && k.itiraz_gun != null ? String(k.itiraz_gun) : '', stil: 'width:120px', 'aria-label': 'İtiraz süresi (gün)', title: 'Bilgi amaçlı; hesapta kesinleşme süresi kullanılır' });
            const durdurur = e('input', { type: 'checkbox' }); durdurur.checked = !k || k.itiraz_durdurur !== false;
            const dayanak = e('input', { type: 'text', placeholder: 'Dayanak (ör. İİK 168–170)', value: (k && k.dayanak) || '', stil: 'width:200px', 'aria-label': 'Dayanak' });
            const aktif = e('input', { type: 'checkbox' }); aktif.checked = !k || k.aktif;
            form.appendChild(e('div', { stil: 'font-weight:600;margin:14px 0 2px', metin: k && k.id ? 'Süreyi düzenle' : 'Yeni süre ekle' }));
            form.appendChild(e('div', { sinif: 'alt', metin: 'Önce takip türünü, yolunu ve şeklini seçin (seçmezseniz bütün takiplere uygulanan varsayılan süre olur), sonra kesinleşme gününü yazın.' }));
            const secenekMetni = function(x, sekil) { return takipAdi(x.ad, x.kod, sekil) + (x.adet ? ' · ' + x.adet + ' dosya' : ''); };
            const doldur = function(el, liste, secili, hepsi, sekil) {
                bos(el);
                el.appendChild(e('option', { value: '', metin: hepsi }));
                liste.forEach(function(x) { el.appendChild(e('option', { value: x.kod, metin: secenekMetni(x, sekil), title: x.ad || '' })); });
                if (secili && !liste.some(function(x) { return x.kod === secili; })) el.appendChild(e('option', { value: secili, metin: 'Kod ' + secili + ' (listede yok)' }));
                el.value = secili;
            };
            const adOner = function(tur, yol, sek) {
                if (!sec.tur) return 'Varsayılan';
                const p = [tur ? takipAdi(tur.ad, tur.kod) : 'Kod ' + sec.tur];
                if (sec.yol) p.push(yol ? takipAdi(yol.ad, yol.kod) : 'Kod ' + sec.yol);
                if (sec.sek) p.push(sek && sek.ornek_no ? 'Örnek ' + sek.ornek_no : sek ? takipAdi(sek.ad, sek.kod, true) : 'Kod ' + sec.sek);
                return p.join(' · ');
            };
            const yenile = function() {
                const tur = agac.find(function(x) { return x.kod === sec.tur; });
                const yol = tur && tur.yollar.find(function(x) { return x.kod === sec.yol; });
                const sek = yol && yol.sekiller.find(function(x) { return x.kod === sec.sek; });
                doldur(turSec, agac, sec.tur, 'Bütün takip türleri (varsayılan)');
                doldur(yolSec, tur ? tur.yollar : [], sec.yol, sec.tur ? 'Bütün yollar' : '— önce takip türü —');
                doldur(sekSec, yol ? yol.sekiller : [], sec.sek, sec.yol ? 'Bütün şekiller' : '— önce takip yolu —', true);
                yolSec.disabled = !sec.tur;
                sekSec.disabled = !sec.yol;
                if (!adElle) ad.value = adOner(tur, yol, sek);
            };
            turSec.addEventListener('change', function() { sec.tur = turSec.value; sec.yol = ''; sec.sek = ''; yenile(); });
            yolSec.addEventListener('change', function() { sec.yol = yolSec.value; sec.sek = ''; yenile(); });
            sekSec.addEventListener('change', function() { sec.sek = sekSec.value; yenile(); });
            yenile();
            form.appendChild(e('div', { sinif: 'i-form' }, [turSec, yolSec, sekSec]));
            form.appendChild(e('div', { sinif: 'i-form', stil: 'margin-top:-4px' }, [ad, gun, itirazGun, e('label', { sinif: 'i-onay' }, [durdurur, 'İtiraz takibi durdurur']), dayanak, e('label', { sinif: 'i-onay' }, [aktif, 'Etkin']),
                e('button', { sinif: 'i-d ana', metin: k && k.id ? 'Kaydet' : 'Ekle', onclick: async function() {
                    try {
                        const s = await istek('kural', { id: duzenlenen, takibin_turu: sec.tur, takibin_yolu: sec.yol, takibin_sekli: sec.sek,
                                                         ad: ad.value, gun: gun.value ? Number(gun.value) : null, aktif: aktif.checked,
                                                         itiraz_gun: itirazGun.value ? Number(itirazGun.value) : null, itiraz_durdurur: durdurur.checked,
                                                         dayanak: dayanak.value });
                        bildir('Kaydedildi' + (s.guncellenen ? '; ' + s.guncellenen + ' borçlunun durumu güncellendi.' : '.'));
                        yukle();
                    } catch (x) { bildir(x.message, 'hata'); }
                } }),
                k ? e('button', { sinif: 'i-d', metin: 'Vazgeç', onclick: function() { formCiz(null); } }) : null]));
        }
        if (!v.kurallar.length) kutu.appendChild(e('div', { sinif: 'i-sarı', metin: 'Henüz süre girilmedi: hiçbir dosyada kesinleşme hesaplanmaz. Önce varsayılan süreyi (takip türü seçmeden) aşağıdan ekleyin.' }));
        else {
            kutu.appendChild(e('table', {}, [
                e('thead', {}, [e('tr', {}, ['Ad', 'Takip türü › yolu › şekli', 'Dosya', 'Kesinleşme', 'İtiraz', 'İtiraz takibi', 'Dayanak', '', ''].map(function(b) { return e('th', { metin: b }); }))]),
                e('tbody', {}, v.kurallar.map(function(k) {
                    const hazir = k.varsayilan;
                    let ikinci;
                    if (hazir) {
                        // Hazır kural silinmez; değiştirildiyse varsayılana döner.
                        ikinci = k.elle_degisti || !k.aktif ? e('button', { sinif: 'i-d kucuk', metin: 'Varsayılana dön',
                            title: 'Hazır değer: ' + (hazir.gun ? hazir.gun + ' gün' : 'kesinleşme yok') + (hazir.itiraz_gun ? ', itiraz ' + hazir.itiraz_gun + ' gün' : '') + (hazir.itiraz_durdurur ? '' : ', itiraz durdurmaz'),
                            onclick: async function() {
                                try { const s = await istek('kural_varsayilan', { id: k.id }); bildir('Varsayılana döndü' + (s.guncellenen ? '; ' + s.guncellenen + ' borçlunun durumu güncellendi.' : '.')); yukle(); }
                                catch (x) { bildir(x.message, 'hata'); }
                            } }) : null;
                    } else {
                        ikinci = e('button', { sinif: 'i-d kucuk tehlike', metin: 'Sil' });
                        ikinci.addEventListener('click', async function() {
                            if (!ikinci.dataset.onay) { ikinci.dataset.onay = '1'; ikinci.textContent = 'Emin misiniz?'; setTimeout(function() { delete ikinci.dataset.onay; ikinci.textContent = 'Sil'; }, 4000); return; }
                            try { await istek('kural_sil', { id: k.id }); bildir('Silindi.', 'tamam'); yukle(); } catch (x) { bildir(x.message, 'hata'); }
                        });
                    }
                    const rozet = !k.aktif ? 'Devre dışı' : !hazir ? 'Sizin kuralınız' : k.elle_degisti ? 'Değiştirildi' : 'Varsayılan';
                    return e('tr', {}, [
                        e('td', {}, [k.ad || (k.takibin_turu ? '' : 'Varsayılan'), e('div', { sinif: 'alt', metin: rozet })]),
                        e('td', { metin: takipYolu(k.takibin_turu, k.turu_ad, k.takibin_yolu, k.yolu_ad, k.takibin_sekli, k.sekli_ad) }),
                        e('td', { metin: k.adet ? String(k.adet) : '—' }),
                        e('td', {}, [e('span', { sinif: 'gun', metin: k.gun ? k.gun + ' gün' : 'Yok' })]),
                        e('td', { metin: k.itiraz_gun ? k.itiraz_gun + ' gün' : '—' }),
                        e('td', { metin: k.gun ? (k.itiraz_durdurur ? 'Durdurur' : 'Durdurmaz') : '—' }),
                        e('td', { sinif: 'alt', metin: k.dayanak || '' }),
                        e('td', { stil: 'text-align:right;white-space:nowrap' }, [e('button', { sinif: 'i-d kucuk', metin: 'Düzenle', onclick: function() { formCiz(k); } })]),
                        e('td', { stil: 'text-align:right;white-space:nowrap' }, [ikinci])
                    ]);
                }))
            ]));
        }
        kutu.appendChild(form);
        formCiz(null);
        // Veritabanındaki takip türleri: kural girerken hangisinin kaç dosyada olduğu
        const dag = e('div', { sinif: 'i-kutu', stil: 'margin-top:14px' }, [e('h3', { metin: 'Dosyalarınızdaki takip türleri' }),
            e('p', { metin: 'İcra dosyalarınızın UYAP\'tan alınan takip türleri ve dosya sayıları. Birine süre girmek için "Süre gir"e basın.' })]);
        if (!v.dagilim.length) dag.appendChild(e('div', { sinif: 'alt', metin: 'Henüz takip türü alınmış dosya yok. Dosya Listesi sekmesinde "UYAP\'tan al: Eksik takip türleri" ile alınır.' }));
        else dag.appendChild(e('table', {}, [
            e('thead', {}, [e('tr', {}, ['Takip türü › yolu › şekli', 'Dosya', 'Örnek dosya', ''].map(function(b) { return e('th', { metin: b }); }))]),
            e('tbody', {}, v.dagilim.map(function(x) {
                return e('tr', {}, [e('td', { metin: takipYolu(x.turu, x.turu_ad, x.yolu, x.yolu_ad, x.sekli, x.sekli_ad) }),
                    e('td', { metin: String(x.adet) }), e('td', { sinif: 'alt', metin: x.ornek || '' }),
                    e('td', { stil: 'text-align:right' }, [e('button', { sinif: 'i-d kucuk', metin: 'Süre gir', onclick: function() {
                        formCiz({ id: null, takibin_turu: x.turu, takibin_yolu: x.yolu, takibin_sekli: x.sekli, ad: '', gun: null, itiraz_gun: null, itiraz_durdurur: true, dayanak: '', aktif: true });
                        form.scrollIntoView({ block: 'center' });
                    } })])]);
            }))
        ]));
        if (v.takip_turu_bilinmeyen) dag.appendChild(e('div', { sinif: 'alt', stil: 'margin-top:8px', metin: 'Takip türü henüz alınmamış icra dosyası: ' + v.takip_turu_bilinmeyen + ' (bunlara varsayılan süre uygulanır). Dosya Listesi sekmesinde "UYAP\'tan al: Eksik takip türleri" ile alınır.' }));
        ana.appendChild(dag);
    }

    // ── Resmî tatiller ──
    // Sabit tarihli resmî tatiller (2429 sayılı Kanun): her yıl aynı gün, tek tıkla eklenir. Dinî bayramlar her yıl
    // değiştiği, yarım günler (arife, 28 Ekim öğleden sonra) ise sürenin kayıp kaymayacağı hukukçunun kararı olduğu için
    // elle girilir; program bunları kendiliğinden eklemez.
    const SABIT_TATILLER = [['01-01', 'Yılbaşı'], ['04-23', 'Ulusal Egemenlik ve Çocuk Bayramı'], ['05-01', 'Emek ve Dayanışma Günü'],
                            ['05-19', 'Atatürk\'ü Anma, Gençlik ve Spor Bayramı'], ['07-15', 'Demokrasi ve Millî Birlik Günü'],
                            ['08-30', 'Zafer Bayramı'], ['10-29', 'Cumhuriyet Bayramı']];
    async function sabitTatilleriEkle(yillar, dugme) {
        const kayitlar = [];
        yillar.forEach(function(y) { SABIT_TATILLER.forEach(function(t) { kayitlar.push({ tarih: y + '-' + t[0], aciklama: t[1] }); }); });
        dugme.disabled = true;
        try {
            let s;
            try { s = await istek('tatil_toplu', { tatiller: kayitlar }); }
            catch (x) {
                // Eski program sürümünde toplu uç yok: tek tek eklenir (her eklemede yeniden hesap yapıldığı için daha yavaş).
                if (!/Böyle bir uç yok/.test(x.message)) throw x;
                for (let i = 0; i < kayitlar.length; i++) s = await istek('tatil', kayitlar[i]);
            }
            bildir(kayitlar.length + ' sabit tarihli resmî tatil eklendi' + (s && s.guncellenen ? '; ' + s.guncellenen + ' borçlunun durumu yeniden hesaplandı.' : '.'));
            yukle();
        } catch (x) { bildir(x.message, 'hata'); dugme.disabled = false; }
    }
    function tatilCiz(liste) {
        bos(govde);
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const kutu = e('div', { sinif: 'i-kutu', stil: 'max-width:680px' }, [e('h3', { metin: 'Resmî tatiller' }),
            e('p', { metin: 'Kesinleşme süresinin son günü hafta sonuna ya da buradaki bir güne denk gelirse ilk iş gününe kayar. Liste değişince bütün borçlular yeniden hesaplanır (UYAP\'a istek atmaz).' })]);
        ana.appendChild(kutu);
        if (!liste.length) kutu.appendChild(e('div', { sinif: 'i-sarı', role: 'note', stil: 'margin-bottom:10px', metin: 'Kayıtlı tatil yok: süreler şu an yalnız hafta sonlarına göre kayıyor; bayrama denk gelen son günler bir gün erken hesaplanır.' }));
        // Tek tıkla: bu yılın ve gelecek yılın sabit tarihli tatilleri (kayıtlı olan gün yeniden eklenmez, adı güncellenir).
        const buYil = new Date().getFullYear();
        const kayitli = {};
        liste.forEach(function(t) { kayitli[t.tarih] = true; });
        const eksikYillar = [buYil, buYil + 1].filter(function(y) { return SABIT_TATILLER.some(function(t) { return !kayitli[y + '-' + t[0]]; }); });
        if (eksikYillar.length) {
            const sabit = e('button', { sinif: 'i-d', type: 'button', metin: eksikYillar.join(' ve ') + (eksikYillar.length > 1 ? ' yıllarının' : ' yılının') + ' sabit tarihli resmî tatillerini ekle',
                title: '1 Ocak, 23 Nisan, 1 Mayıs, 19 Mayıs, 15 Temmuz, 30 Ağustos ve 29 Ekim (yıl başına 7 gün)' });
            sabit.addEventListener('click', function() { sabitTatilleriEkle(eksikYillar, sabit); });
            kutu.appendChild(e('div', { sinif: 'i-eylem', stil: 'margin:0 0 4px' }, [sabit]));
        }
        kutu.appendChild(e('div', { sinif: 'alt', stil: 'margin-bottom:10px', metin: 'Dinî bayramlar (Ramazan, Kurban) her yıl değişir; arife günleri ve 28 Ekim öğleden sonra yarım gündür. Bunları program kendiliğinden eklemez: aşağıdan elle ekleyin.' }));
        const tarih = e('input', { type: 'date', 'aria-label': 'Tatil günü' });
        const aciklama = e('input', { type: 'text', placeholder: 'Açıklama (ör. Ramazan Bayramı 1. gün)', 'aria-label': 'Açıklama', stil: 'flex:1;min-width:160px' });
        kutu.appendChild(e('div', { sinif: 'i-form' }, [tarih, aciklama, e('button', { sinif: 'i-d ana', metin: 'Tatil ekle', onclick: async function() {
            if (!tarih.value) { bildir('Önce tatil gününü seçin.'); tarih.focus(); return; }
            try { await istek('tatil', { tarih: tarih.value, aciklama: aciklama.value }); bildir('Eklendi.'); yukle(); } catch (x) { bildir(x.message, 'hata'); }
        } })]));
        if (!liste.length) return;
        kutu.appendChild(e('div', { sinif: 'alt', stil: 'margin:8px 0 2px', metin: liste.length + ' tatil günü kayıtlı.' }));
        kutu.appendChild(e('table', {}, [e('tbody', {}, liste.map(function(t) {
            const sil = e('button', { sinif: 'i-d kucuk tehlike', metin: 'Sil', onclick: async function() {
                try { await istek('tatil_sil', { tarih: t.tarih }); bildir('Silindi.', 'tamam'); yukle(); } catch (x) { bildir(x.message, 'hata'); }
            } });
            return e('tr', {}, [e('td', { metin: gunMetni(t.tarih), stil: 'white-space:nowrap' }), e('td', { metin: t.aciklama || '' }),
                                e('td', { stil: 'text-align:right' }, [sil])]);
        }))]));
    }

    // ── Dosya Bağları (28.11.2026; sunucu: src/icra_bag.rs) ──
    // Bizim alacaklı vekili olduğumuz takip dosyası ile aynı müvekkil ve aynı borçlu üzerinden bağlanan talimat, satış
    // (diğer haciz alacaklısı), rehin ve iflas dosyaları. Yalnız adla eşleşen bağ kullanıcı onaylayana kadar geçersizdir.
    const BAG_TUR = { talimat: 'Talimat', diger_haciz: 'Diğer haciz', rehin: 'Rehin / ipotek', iflas: 'İflas' };
    const SATISI_YAPAN = { biz: 'Satışı biz yapıyoruz', baskasi: 'Satışı başkası yapıyor', iflas_idaresi: 'Satışı iflas idaresi yapar' };
    const BAG_ESLESME = {
        evrak: ['Talimat yazısı', 'Talimat gönderme yazısının gönderen dairesi ve dosya numarası bu dosyayı gösteriyor'],
        kimlik: ['Kimlik', 'Borçlu iki dosyada aynı kimlikle (TCKN / MERSİS / vergi no) kayıtlı'],
        ad: ['Yalnız ad', 'Borçlu yalnız adıyla eşleşti: aynı kişi olduğunu kontrol edip onaylayın']
    };
    const BAG_DURUM = { bekliyor: 'Onay bekliyor', otomatik: 'Geçerli (otomatik)', onaylandi: 'Onaylandı', reddedildi: 'Reddedildi' };
    function bagCiz() {
        const eski = govde.querySelector('.i-ana');
        const yer = eski ? eski.scrollTop : 0;
        bos(govde);
        const ana = e('div', { sinif: 'i-ana' });
        govde.appendChild(ana);
        const l = d.bag.liste || { satirlar: [], sayilar: {} };
        const say = l.sayilar || {};
        const secim = [['bekliyor', 'Onay bekleyen'], ['gecerli', 'Geçerli'], ['reddedildi', 'Reddedilen'], ['hepsi', 'Tümü']];
        ana.appendChild(e('div', { sinif: 'i-arac', stil: 'display:flex;gap:6px;flex-wrap:wrap;align-items:center' }, secim.map(function(x) {
            const n = x[0] === 'hepsi' ? (say.bekliyor || 0) + (say.gecerli || 0) + (say.reddedildi || 0) : (say[x[0]] || 0);
            return e('button', { sinif: 'i-d kucuk' + (d.bag.durum === x[0] ? ' ana' : ''), type: 'button', 'aria-pressed': d.bag.durum === x[0] ? 'true' : 'false',
                metin: x[1] + ' (' + n + ')', onclick: function() { d.bag.durum = x[0]; d.bag.liste = null; yukle(); } });
        })));
        ana.appendChild(e('p', { sinif: 'alt', stil: 'margin:4px 0 10px', metin: 'Takip dosyamız ile aynı müvekkil ve aynı borçlu üzerinden bulunan açık talimat, diğer haciz, rehin ve iflas dosyaları. '
            + 'Bağlı dosyada alacaklı vekiliysek satışı biz, diğer haciz / rehin alacaklısıysak başkası yapıyor demektir. '
            + 'Borçlu yalnız adıyla eşleştiyse bağ, siz onaylayana kadar kullanılmaz; reddettiğiniz bağ yeniden önerilmez. '
            + 'Bağlı dosyanın evrakında satış talebi, kıymet takdiri, satış ilanı gibi bir evrak görülürse "satış başlamış olabilir" diye onayınıza sunulur.' }));
        if (!l.satirlar.length) {
            ana.appendChild(e('div', { sinif: 'silik', stil: 'padding:12px 0', metin: d.bag.durum === 'bekliyor' ? 'Onay bekleyen bağ yok.' : 'Bu durumda bağ yok.' }));
            if (d.secili) panelCiz();
            return;
        }
        const dosyaHucresi = function(x, ek) {
            return e('td', { sinif: 'tek', title: x.birim + ' ' + x.dosya_no + (x.tur ? ' · ' + x.tur : '') + (x.acik ? '' : ' · Kapalı') }, [
                e('a', { href: '#', metin: x.dosya_no, onclick: function(ev) { ev.preventDefault(); dosyaAc(x.id); } }),
                e('div', { sinif: 'alt', metin: x.birim + (ek ? ' · ' + ek : '') + (x.acik ? '' : ' · Kapalı') })]);
        };
        const karar = function(b, onay) {
            return async function(ev) {
                const btn = ev.currentTarget;
                btn.disabled = true;
                try { await istek('bag_karari', { id: b.id, onay: onay }); bildir(onay ? 'Bağ onaylandı.' : 'Bağ reddedildi.'); await yukle(); }
                catch (x) { btn.disabled = false; bildir(x.message, 'hata'); }
            };
        };
        const satisKarar = function(b, onay) {
            return async function(ev) {
                const btn = ev.currentTarget;
                btn.disabled = true;
                try { await istek('satis_karari', { dosya: b.bagli.id, onay: onay }); bildir(onay ? 'Satış başladı olarak işaretlendi.' : 'Satış işareti reddedildi.'); await yukle(); }
                catch (x) { btn.disabled = false; bildir(x.message, 'hata'); }
            };
        };
        const satisHucresi = function(b) {
            const x = b.bagli, kanit = x.satis_kanit ? x.satis_kanit + (x.satis_kanit_tarihi ? ' · ' + x.satis_kanit_tarihi : '') : '';
            const parca = [e('div', { metin: SATISI_YAPAN[b.satisi_yapan] || '—' })];
            if (x.satis_durumu === 'bekliyor') {
                parca.push(e('div', { sinif: 'alt', stil: 'color:#a15c00', title: kanit, metin: 'Satış başlamış olabilir: ' + kanit }));
                parca.push(e('div', { stil: 'display:flex;gap:4px;margin-top:3px' }, [
                    e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Satış başladı', title: 'Bu evraka göre satış işlemleri başladı', onclick: satisKarar(b, true) }),
                    e('button', { sinif: 'i-d kucuk tehlike', type: 'button', metin: 'Hayır', title: 'Bu evrak satışın başladığını göstermiyor', onclick: satisKarar(b, false) })]));
            } else if (x.satis_durumu === 'onaylandi') {
                parca.push(e('div', { sinif: 'alt', title: kanit, metin: 'Satış başladı (onaylı)' + (kanit ? ': ' + kanit : '') }));
            } else if (x.satis_durumu === 'reddedildi') {
                parca.push(e('div', { sinif: 'alt silik', title: kanit, metin: 'Satış evrakı reddedildi' }));
            } else {
                parca.push(e('div', { sinif: 'alt silik', metin: 'Satış evrakı görülmedi' }));
            }
            return e('td', {}, parca);
        };
        const sutunlar = ['Bağ türü', 'Takip dosyamız', 'Bağlı dosya', 'Borçlu', 'Müvekkil', 'Eşleşme', 'Satış', 'Durum', ''];
        const tablo = e('table', { sinif: 'dl' }, [e('thead', {}, [e('tr', {}, sutunlar.map(function(b) { return e('th', { metin: b }); }))])]);
        tablo.appendChild(e('tbody', {}, l.satirlar.map(function(b) {
            const es = BAG_ESLESME[b.eslesme] || [b.eslesme, ''];
            const roller = (b.bagli.bizim_roller || []).filter(function(r, i, a) { return a.indexOf(r) === i; }).join(', ');
            const islem = [];
            if (b.durum !== 'onaylandi' && b.durum !== 'otomatik') islem.push(e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Onayla', onclick: karar(b, true) }));
            if (b.durum !== 'reddedildi') islem.push(e('button', { sinif: 'i-d kucuk tehlike', type: 'button', metin: 'Reddet', onclick: karar(b, false) }));
            return e('tr', {}, [
                e('td', { metin: BAG_TUR[b.tur] || b.tur }),
                dosyaHucresi(b.ana, ''),
                dosyaHucresi(b.bagli, roller ? 'tarafımız: ' + roller : ''),
                e('td', { sinif: 'tek', title: b.borclu, metin: b.borclu || '—' }),
                e('td', { sinif: 'tek', title: (b.bagli.bizim_taraflar || []).join('\n'), metin: b.muvekkil || (b.bagli.bizim_taraflar || [])[0] || '—' }),
                e('td', { title: es[1] }, [b.eslesme === 'ad' ? e('span', { stil: 'color:#a15c00', metin: es[0] }) : es[0]]),
                satisHucresi(b),
                e('td', { title: b.onay_zamani ? (b.onaylayan ? b.onaylayan + ' · ' : '') + b.onay_zamani : '' }, [BAG_DURUM[b.durum] || b.durum,
                    b.onay_zamani ? e('div', { sinif: 'alt', metin: b.onay_zamani }) : null]),
                e('td', { stil: 'white-space:nowrap;text-align:right' }, islem)
            ]);
        })));
        ana.appendChild(tabloKutusu(tablo, 'bag'));
        if (l.satirlar.length >= 3000) ana.appendChild(e('div', { sinif: 'alt', metin: 'İlk 3000 bağ gösteriliyor.' }));
        if (d.secili) panelCiz();
        ana.scrollTop = yer;
    }

    // ── Bağlantılar ──
    // Menüde başka bir bağlantıya basınca sayfa görev çubuğuna küçülür (UYAP'ın kendi sayfası görünür).
    document.addEventListener('click', function(ev) {
        if (gorunum !== 'acik') return;
        const a = ev.target.closest && ev.target.closest('#av-sidebar-wrapper a, #av-sidebar-wrapper button.sideLink');
        if (a && !a.closest('#cu-menu-icra') && !a.closest('.fav-menu-icon')) kucult();
    }, true);
    document.addEventListener('keydown', function(ev) {
        if (onde() && ev.key === 'Escape' && d.dp && d.dp.isPencere) { d.dp.isPencere = null; aktifCiz(); return; }
        if (onde() && ev.key === 'Escape' && dpOnde() && !ev.target.closest('input,select,textarea')) { dpKapat(); return; }
        if (onde() && ev.key === 'Escape' && d.secili && !ev.target.closest('input,select')) { d.secili = null; aktifCiz(); }
    });
    // Bu sayfadan açılan dosya kartı küçültüldü / kapatıldı: sayfa küçükse yeniden öne gelir (açıksa zaten kartın
    // altında duruyor, kart gidince görünür).
    function kartDinle() {
        if (!window.__cuKartKapaninca) return false;
        window.__cuKartKapaninca(function(anahtar) {
            if (!icradanAcilan.has(anahtar)) return;
            icradanAcilan.delete(anahtar);
            if (gorunum === 'kucuk') ac(false);
            // Kartta talep gönderilmiş olabilir: Taleplerim açıksa yenilenir.
            setTimeout(function() { talepImzaDenetle(true); }, 800);
        });
        return true;
    }
    if (!kartDinle()) setTimeout(kartDinle, 1000);
    window.addEventListener('resize', yerlestir);
    setInterval(function() { menuGirisi(); yerlestir(); gorevGuncelle(false); }, 700);
    menuGirisi();
    try {
        const v = sessionStorage.getItem(ACIK_ANAHTAR);
        if (v === '1') setTimeout(function() { ac(false); }, 300);
        else if (v === 'k') { gorunum = 'kucuk'; setTimeout(function() { gorevGuncelle(true); }, 300); }
    } catch (x) {}
    window.__cuIcraTakipAc = function() { ac(true); };
    // Başka ekrandan (İş Listesi) dosya penceresi: sayfa öne gelir (İş Listesi görev çubuğuna iner), dosya ve pencere açılır.
    // `geri`: pencere kapanınca çağrılır (Dava Takip kendi sayfasına döner; 15.12.2026).
    window.__cuDosyaPenceresi = async function(id, geri) {
        id = Number(id);
        if (!id) return;
        ac(true);
        if (d.dp && d.dp.id === id) { d.dp.kucuk = false; if (geri) d.dp.geri = geri; if (!d.secili || d.secili.id !== id) await dosyaAc(id); else aktifCiz(); gorevGuncelle(true); return; }
        if (!d.secili || d.secili.id !== id) await dosyaAc(id);
        if (d.secili && d.secili.id === id && (!d.dp || d.dp.id !== id)) dpAc(id);
        if (d.dp && d.dp.id === id) d.dp.geri = geri || null;
    };
})();
