// ═══════════════════════════════════════════════════════════════════════════════════════
// ÇOKLU UYAP — UYAP DOSYA KARTINDAN BÜROYA EKLE / BÜRO PENCERESİ (05.12.2026)
// ═══════════════════════════════════════════════════════════════════════════════════════
// Kullanıcı isteği: "Bir dosyaya girdiğimde o dosya veritabanına işli değilse veritabanına işleyecek bir buton olsun;
// çekilecek verileri kullanıcıya soralım." UYAP kartının başlığına tek düğme:
//   - Dosya büro veritabanında varsa "Büro penceresi": kart görev çubuğuna küçülür, aynı dosya büronun dosya
//     penceresinde açılır (icra.js, __cuDosyaPenceresi).
//   - Yoksa "Büroya ekle": hangi verilerin UYAP'tan çekileceği sorulur. Künye kartın kendi verisinden yazılır (istek
//     yok); seçilen parçalar tek dosya işiyle çekilir (POST /__uyap_agent__/icra_guncelle/dosya {ekle, kart, …};
//     icra_guncelle.rs karttan_kunye + tek_dosya). İş bitince düğme "Büro penceresi" olur.
// Şimdilik yalnız icra dairesi dosyaları (tek dosya işi icra dosyası ister); öbür kartlarda düğme çıkmaz.
// Durum her dosya için sayfa ömründe bir kez sorulur (kart_dosya: yalnız birim no + dosya no gider).
(function() {
    'use strict';
    if (window.__cuBuroyaEkle) return;
    window.__cuBuroyaEkle = true;

    const VERI = '/__cu__/veri/is/';
    const GT = '/__uyap_agent__/icra_guncelle/dosya';
    const SON = ['bitti', 'hata', 'iptal'];
    const durum = {};          // anahtar → { dosya: id|null, sorgu: Promise|null, is: {id, t}|null }

    function bildir(m, tur) { if (window.__uyapBildirim) window.__uyapBildirim(m, tur); }
    function b64url(m) {
        const b = new TextEncoder().encode(String(m || ''));
        let s = '';
        b.forEach(function(x) { s += String.fromCharCode(x); });
        return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
    }
    function icraDairesiMi(v) {
        const ad = String(v.birimAdi || '').replace(/İ/g, 'i').replace(/I/g, 'i').toLowerCase();
        return ad.indexOf('icra') >= 0 && ad.indexOf('mahkeme') < 0;
    }
    function anahtar(v) { return String(v.birimId) + '|' + String(v.dosyaNo); }
    function kartAlanlari(v) {
        const a = window.__uyapKartAlanlari ? window.__uyapKartAlanlari(v) : v;
        const k = {};
        ['dosyaId', 'dosyaNo', 'birimId', 'birimAdi', 'dosyaTurKod', 'dosyaTurKodAciklama', 'dosyaTur', 'dosyaDurum', 'dosyaDurumKod',
         'birimTuru1', 'birimTuru2', 'birimTuru3'].forEach(function(x) { if (a[x] != null) k[x] = a[x]; });
        if (!k.dosyaTurKodAciklama && v.dosyaTur) k.dosyaTurKodAciklama = v.dosyaTur;
        return k;
    }

    async function veriYanit(r) {
        let j = null;
        try { j = await r.json(); } catch (x) {}
        if (!j) throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + ').');
        if (j.error || j.ok === false) throw new Error(j.error || j.hata || 'İşlem yapılamadı.');
        return j.veri !== undefined ? j.veri : j;
    }
    function buroDosyasi(v, tazele) {
        const a = anahtar(v);
        const s = durum[a] || (durum[a] = { dosya: undefined, sorgu: null, is: null });
        if (tazele) { s.dosya = undefined; s.sorgu = null; }
        if (s.dosya !== undefined) return Promise.resolve(s.dosya);
        if (!s.sorgu) {
            const kart64 = b64url(JSON.stringify({ birimId: String(v.birimId), dosyaNo: String(v.dosyaNo) }));
            s.sorgu = fetch(VERI + 'kart_dosya?kart64=' + kart64, { credentials: 'include', cache: 'no-store' })
                .then(veriYanit)
                .then(function(j) { s.dosya = j && j.dosya_id ? Number(j.dosya_id) : null; return s.dosya; })
                .catch(function() { s.sorgu = null; return undefined; });
        }
        return s.sorgu;
    }

    // ── Kart başlığındaki düğme ──
    function dugmeYaz(b, ikon, metin, ipucu) {
        const m = b.querySelector('[data-metin]');
        if (m && m.textContent === metin && b.title === ipucu) return;
        b.innerHTML = '<div class="dx-button-content"><span class="dx-icon fe ' + ikon + '"></span> <span data-metin>' + metin + '</span></div>';
        b.title = ipucu;
    }
    // İki düğme (kullanıcı bulgusu 05.12.2026: dosya büroda yokken "Büro penceresi" hiç görünmüyordu):
    //   [Büro penceresi]  her zaman; dosya büroda yoksa önce ekleme penceresi açılır, iş bitince büro penceresi açılır.
    //   [Büroya ekle]     dosya büroda yoksa; varsa [Büroda güncelle] (aynı pencere, künye ve seçilen parçalar yeniden).
    function isSuruyor(s) { return !!(s && s.is && SON.indexOf(s.is.t && s.is.t.durum) < 0); }
    function dugmeGuncelle(b, v) {
        const s = durum[anahtar(v)];
        const ac = b.hasAttribute('data-cu-buro-ac');
        if (isSuruyor(s)) {
            if (ac) dugmeYaz(b, 'icon-folder', 'Büro penceresi', 'Dosya büroya ekleniyor; bitince açabilirsiniz');
            else dugmeYaz(b, 'icon-loader', 'Büroya ekleniyor…', (s.is.t && s.is.t.mesaj) || 'UYAP\'tan alınıyor');
            b.setAttribute('data-durum', 'is');
            return;
        }
        if (!s || s.dosya === undefined) {
            if (ac) dugmeYaz(b, 'icon-folder', 'Büro penceresi', 'Dosyanın büro veritabanında olup olmadığına bakılıyor');
            else dugmeYaz(b, 'icon-database', 'Büro…', 'Dosyanın büro veritabanında olup olmadığına bakılıyor');
            b.setAttribute('data-durum', 'bilinmiyor');
            return;
        }
        if (ac) dugmeYaz(b, 'icon-folder', 'Büro penceresi', s.dosya ? 'Bu dosyayı büronun dosya penceresinde aç (kart görev çubuğuna küçülür)'
            : 'Dosya büroda yok: önce hangi verilerin alınacağını seçip ekleyin; bitince büro penceresi açılır');
        else if (s.dosya) dugmeYaz(b, 'icon-refresh-cw', 'Büroda güncelle', 'Dosyanın büro kaydını UYAP\'tan yeniden al (seçtiğiniz parçalar)');
        else dugmeYaz(b, 'icon-plus-circle', 'Büroya ekle', 'Dosya büro veritabanında yok: hangi verilerin UYAP\'tan alınacağını seçip ekleyin');
        b.setAttribute('data-durum', s.dosya ? 'var' : 'yok');
    }
    function tikla(b) {
        const kart = b.closest('.dosya-sorgula-popup');
        const v = kart && window.__uyapKartVerisi && window.__uyapKartVerisi(kart);
        if (!v || !v.birimId || !v.dosyaNo) { bildir('Bu kartın dosya bilgisi okunamadı; kartı kapatıp yeniden açın.'); return; }
        const s = durum[anahtar(v)];
        const d = b.getAttribute('data-durum');
        const ac = b.hasAttribute('data-cu-buro-ac');
        if (d === 'is') { bildir((s && s.is && s.is.t && s.is.t.mesaj) || 'Dosya büroya ekleniyor…'); return; }
        if (d === 'bilinmiyor') { buroDosyasi(v, true).then(function() { tara(); }); return; }
        if (ac && d === 'var' && s && s.dosya) {
            if (!window.__cuDosyaPenceresi) { bildir('Büro dosya penceresi bu sayfada açılamıyor.'); return; }
            if (window.__cuGorunurKartiKucult) window.__cuGorunurKartiKucult();
            window.__cuDosyaPenceresi(s.dosya);
            return;
        }
        secimPenceresi(v, { ac: ac, guncelle: d === 'var' });
    }
    function dugmeKur(baslik, ozellik) {
        let b = baslik.querySelector('[' + ozellik + ']');
        if (b) return b;
        const dayanak = window.__uyapBaslikDayanagi(baslik);
        const yer = dayanak ? dayanak.parentElement : null;
        if (!yer) return null;
        b = document.createElement('div');
        b.setAttribute(ozellik, '1');
        b.setAttribute('role', 'button');
        b.setAttribute('tabindex', '0');
        b.className = 'dx-widget dx-button dx-button-mode-outlined dx-button-normal dx-button-has-text dx-button-has-icon adalet-button';
        b.style.marginRight = '6px';
        b.addEventListener('click', function(ev) { ev.stopPropagation(); tikla(b); });
        b.addEventListener('keydown', function(ev) { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); tikla(b); } });
        yer.insertBefore(b, dayanak);
        return b;
    }
    function tara() {
        if (!window.__uyapKartVerisi || !window.__uyapBaslikDayanagi) return;
        document.querySelectorAll('.dosya-sorgula-popup .dx-popup-title').forEach(function(baslik) {
            const kart = baslik.closest('.dosya-sorgula-popup');
            const v = window.__uyapKartVerisi(kart);
            if (!v || !v.birimId || !v.dosyaNo || !icraDairesiMi(v)) return;
            const ekle = dugmeKur(baslik, 'data-cu-buro');
            const ac = dugmeKur(baslik, 'data-cu-buro-ac');
            if (!ekle || !ac) return;
            if (ac.nextElementSibling !== ekle) ekle.parentElement.insertBefore(ac, ekle);   // sıra: [Büro penceresi] [Büroya ekle]
            // Kart başka dosyaya geçtiyse (UYAP aynı kartı yeniden kullanır) düğmeler o dosyanın durumunu gösterir.
            const a = anahtar(v);
            if (ekle.getAttribute('data-anahtar') !== a) {
                ekle.setAttribute('data-anahtar', a);
                buroDosyasi(v).then(function() { dugmeGuncelle(ekle, v); dugmeGuncelle(ac, v); });
            }
            dugmeGuncelle(ekle, v);
            dugmeGuncelle(ac, v);
        });
    }

    // ── Seçim penceresi ──
    const SECENEKLER = [
        { ad: 'taraf', etiket: 'Taraf bilgileri ve borçlu listesi', alt: 'Alacaklı, borçlu, vekiller; adresler ve kimlik bilgileri', acik: true },
        { ad: 'tebligat', etiket: 'Tebligatlar', alt: 'Evrak listesindeki tebligat belgeleri ve durumları', acik: true },
        { ad: 'ptt', etiket: 'PTT barkod sorgusu', alt: 'Tebligatların PTT\'deki son durumu (Tebligatlar seçiliyse)', acik: true, bagli: 'tebligat' },
        { ad: 'mali', etiket: 'Dosya hesabı ve tahsilatlar', alt: 'Alacak kalemleri, tahsilat / reddiyat', acik: true },
        { ad: 'safahat', etiket: 'Safahat', alt: 'Dosyadaki işlemlerin tarih sırasıyla listesi', acik: true },
        { ad: 'haciz', etiket: 'Haciz durumu', alt: 'Haciz talepleri, kararlar, haciz yazıları ve gelen cevaplar (işveren / maaş bilgisi, tapu, araç…) okunur; haciz adımları yeniden hesaplanır', acik: true },
        { ad: 'banka_cevabi', etiket: 'Banka cevaplarını da oku', alt: 'Taranmış banka cevapları indirilip okunur (büyük dosyalar; daha uzun sürer)', acik: true, bagli: 'haciz' },
        { ad: 'liste', etiket: 'Evrak listesi', alt: 'Belgelerin listesi', acik: true },
        { ad: 'belgeler', etiket: 'Belgelerin kendisi', alt: 'Bütün belgeler ve ekleri indirilip bu bilgisayara kaydedilir; sonra UYAP\'a gitmeden açılır (belge sayısı kadar istek)', acik: true, bagli: 'liste' },
        { ad: 'kesinlesme', etiket: 'Kesinleşme durumu', alt: 'Borçluların takibinin UYAP\'ta kesinleşip kesinleşmediği (Taraf bilgileri seçiliyse; sorgu hakkı harcamaz). Kesinleştirme talebi gönderilmez.', acik: true, bagli: 'taraf' },
    ];
    // Son seçim hatırlanır (kullanıcı kararı 05.12.2026); ilk kullanımda SECENEKLER'deki varsayılanlar.
    const SECIM_DEPO = 'cokluuyapBuroyaEkleSecim2';   // 13.12.2026: haciz seçenekleri eklendi, herkes en kapsamlı seçimle başlar
    function sonSecim() {
        try { const v = JSON.parse(localStorage.getItem(SECIM_DEPO) || 'null'); return v && typeof v === 'object' ? v : {}; } catch (x) { return {}; }
    }
    function secimKaydet(sec) { try { localStorage.setItem(SECIM_DEPO, JSON.stringify(sec)); } catch (x) {} }
    function stilKur() {
        if (document.getElementById('cu-buro-stil')) return;
        const st = document.createElement('style');
        st.id = 'cu-buro-stil';
        st.textContent =
            '.cu-buro-ort{position:fixed;inset:0;background:rgba(0,0,0,.35);z-index:100000;display:flex;align-items:center;justify-content:center}' +
            '.cu-buro-kutu{background:#fffdf6;color:#2b2b2b;border-radius:10px;box-shadow:0 10px 40px rgba(0,0,0,.3);width:min(520px,94vw);max-height:90vh;overflow:auto;padding:18px 20px;font-size:14px}' +
            'html[data-theme="dark"] .cu-buro-kutu{background:#23262b;color:#e6e6e6}' +
            '.cu-buro-kutu h3{margin:0 0 4px;font-size:17px}.cu-buro-kutu .cu-buro-dosya{opacity:.75;margin-bottom:12px}' +
            '.cu-buro-sec{display:flex;gap:10px;align-items:flex-start;padding:7px 4px;border-radius:6px;cursor:pointer}' +
            '.cu-buro-sec:hover{background:rgba(0,0,0,.04)}.cu-buro-sec input{margin-top:3px;width:16px;height:16px;flex:0 0 16px}' +
            '.cu-buro-sec small{display:block;opacity:.7;font-size:12px}.cu-buro-sec.pasif{opacity:.45}' +
            '.cu-buro-sabit{padding:7px 4px;opacity:.8}.cu-buro-not{font-size:12px;opacity:.75;margin-top:10px}' +
            '.cu-buro-dugmeler{display:flex;gap:8px;justify-content:flex-end;margin-top:16px}' +
            '.cu-buro-dugmeler button{padding:7px 16px;border-radius:6px;border:1px solid #c9b46a;background:transparent;cursor:pointer;font:inherit;color:inherit}' +
            '.cu-buro-dugmeler button.ana{background:#e9c54a;border-color:#e9c54a;color:#2b2b2b;font-weight:600}' +
            '.cu-buro-dugmeler button:disabled{opacity:.5;cursor:default}' +
            '.cu-buro-durum{margin-top:12px;padding:8px 10px;border-radius:6px;background:rgba(233,197,74,.18);white-space:pre-wrap}' +
            '.cu-buro-durum.hata{background:rgba(200,40,40,.12)}' +
            '.cu-yt-satir{padding:7px 4px;border-bottom:1px solid rgba(0,0,0,.08)}.cu-yt-satir:last-of-type{border-bottom:0}' +
            '.cu-yt-satir small{display:block;opacity:.7;font-size:12px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}' +
            '.cu-yt-satir .cu-yt-durum{font-size:12px;margin-top:2px}.cu-yt-satir .cu-yt-durum.hata{color:#b3261e}' +
            'html[data-theme="dark"] .cu-yt-satir .cu-yt-durum.hata{color:#ff8a80}' +
            '.cu-yt-ici{display:block;width:100%;max-width:100%;box-sizing:border-box;flex:0 0 100%;white-space:normal;margin-top:12px;padding-top:10px;border-top:1px solid rgba(0,0,0,.12);text-align:left;font-size:14px;font-weight:normal;height:auto;min-height:0}' +
            'html[data-theme="dark"] .cu-yt-ici{border-top-color:rgba(255,255,255,.15)}' +
            '.cu-yt-ici .cu-yt-soru{font-weight:600}.cu-yt-ici .cu-yt-taraf{display:block;opacity:.75;font-size:12px;margin-top:3px}' +
            '.cu-yt-ici .cu-yt-durum{font-size:13px;margin-top:6px}.cu-yt-ici .cu-yt-durum.hata{color:#b3261e}' +
            'html[data-theme="dark"] .cu-yt-ici .cu-yt-durum.hata{color:#ff8a80}.cu-yt-ici .cu-buro-dugmeler{margin-top:10px}';
        document.head.appendChild(st);
    }
    // Seçim kutuları (Büroya ekle ve İcra Takip Süreçleri → Dosya ara ve ekle ortak; son seçim ortak hatırlanır).
    // Dönen oku(): seçim (bağlı olduğu seçenek kapalıysa false) ve kaydeder.
    function secimKutulari(kutu) {
        stilKur();
        const kutular = {};
        const onceki = sonSecim();
        SECENEKLER.forEach(function(s) {
            const l = document.createElement('label'); l.className = 'cu-buro-sec';
            const i = document.createElement('input'); i.type = 'checkbox'; i.checked = typeof onceki[s.ad] === 'boolean' ? onceki[s.ad] : s.acik; kutular[s.ad] = i;
            const m = document.createElement('div');
            const b = document.createElement('div'); b.textContent = s.etiket;
            const k = document.createElement('small'); k.textContent = s.alt;
            m.appendChild(b); m.appendChild(k); l.appendChild(i); l.appendChild(m); kutu.appendChild(l);
            if (s.bagli) l.setAttribute('data-bagli', s.bagli);
        });
        const bagliGuncelle = function() {
            kutu.querySelectorAll('[data-bagli]').forEach(function(l) {
                const ust = kutular[l.getAttribute('data-bagli')];
                const i = l.querySelector('input');
                i.disabled = !ust.checked;
                l.classList.toggle('pasif', !ust.checked);
            });
        };
        Object.keys(kutular).forEach(function(a) { kutular[a].addEventListener('change', bagliGuncelle); });
        bagliGuncelle();
        return {
            kutular: kutular,
            oku: function() {
                const sec = {}, isaret = {};
                Object.keys(kutular).forEach(function(a) { isaret[a] = kutular[a].checked; sec[a] = kutular[a].checked && !kutular[a].disabled; });
                secimKaydet(isaret);
                return sec;
            },
            kilitle: function(k) { Object.keys(kutular).forEach(function(a) { kutular[a].disabled = k; }); if (!k) bagliGuncelle(); }
        };
    }
    // Tek dosya işinin "Büroya ekle" gövdesi (kart: karttan_kunye alanları).
    function istekGovdesi(kart, sec) {
        const govde = { ekle: true, kart: kart, taraf: sec.taraf, tebligat: sec.tebligat, ptt: sec.tebligat && sec.ptt, mali: sec.mali, safahat: sec.safahat,
            kesinlesme: !!(sec.taraf && sec.kesinlesme), haciz: !!sec.haciz, konu: !!sec.haciz, banka_cevabi: !!(sec.haciz && sec.banka_cevabi) };
        if (sec.liste) govde.belge = sec.belgeler ? { tumu: true } : { liste: true };
        return govde;
    }
    // Büro penceresindeki "Dosyayı UYAP'tan al" düğmeleri de aynı seçimi sorar (13.12.2026, kullanıcı: "Üç butonu da en
    // kapsamlı halde ele al. Kullanıcı basınca sorsun hangilerini güncelleyelim diye"). Döner: seçim ya da null (vazgeçti).
    function sor(o) {
        o = o || {};
        stilKur();
        return new Promise(function(coz) {
            const ort = document.createElement('div'); ort.className = 'cu-buro-ort';
            const kutu = document.createElement('div'); kutu.className = 'cu-buro-kutu';
            kutu.setAttribute('role', 'dialog'); kutu.setAttribute('aria-modal', 'true'); kutu.setAttribute('aria-label', o.baslik || 'UYAP\'tan al');
            ort.appendChild(kutu);
            const h = document.createElement('h3'); h.textContent = o.baslik || 'Dosyayı UYAP\'tan al'; kutu.appendChild(h);
            if (o.dosya) { const dd = document.createElement('div'); dd.className = 'cu-buro-dosya'; dd.textContent = o.dosya; kutu.appendChild(dd); }
            const sabit = document.createElement('div'); sabit.className = 'cu-buro-sabit';
            sabit.textContent = '✔ Dosyanın durumu ve takip türü: her zaman. Hangilerini güncelleyelim?';
            kutu.appendChild(sabit);
            const sk = secimKutulari(kutu);
            const not = document.createElement('div'); not.className = 'cu-buro-not';
            not.textContent = 'Seçimin hatırlanır. UYAP\'ta bir şey değişmez, sorgu hakkı harcanmaz; kesinleştirme talebi için ayrıca onayın istenir.';
            kutu.appendChild(not);
            const dug = document.createElement('div'); dug.className = 'cu-buro-dugmeler';
            const vazgec = document.createElement('button'); vazgec.type = 'button'; vazgec.textContent = 'Vazgeç';
            const al = document.createElement('button'); al.type = 'button'; al.className = 'ana'; al.textContent = o.dugme || 'UYAP\'tan al';
            dug.appendChild(vazgec); dug.appendChild(al); kutu.appendChild(dug);
            const bitir = function(sonuc) { ort.remove(); document.removeEventListener('keydown', tus, true); coz(sonuc); };
            const tus = function(ev) { if (ev.key === 'Escape') { ev.stopPropagation(); bitir(null); } };
            document.addEventListener('keydown', tus, true);
            vazgec.addEventListener('click', function() { bitir(null); });
            ort.addEventListener('click', function(ev) { if (ev.target === ort) bitir(null); });
            al.addEventListener('click', function() { bitir(sk.oku()); });
            document.body.appendChild(ort);
            al.focus();
        });
    }
    window.__cuBuroyaEkle = { secimKutulari: secimKutulari, istekGovdesi: istekGovdesi, sor: sor };
    // sec: { ac: iş bitince büro penceresi kendiliğinden açılır ("Büro penceresi" düğmesinden, dosya büroda yokken) }
    function secimPenceresi(v, sec) {
        sec = sec || {};
        stilKur();
        const ort = document.createElement('div');
        ort.className = 'cu-buro-ort';
        const kutu = document.createElement('div');
        kutu.className = 'cu-buro-kutu';
        kutu.setAttribute('role', 'dialog');
        kutu.setAttribute('aria-modal', 'true');
        kutu.setAttribute('aria-label', 'Büroya ekle');
        ort.appendChild(kutu);
        const h = document.createElement('h3'); h.textContent = sec.ac ? 'Dosya büroda yok: önce büroya ekleyin' : (sec.guncelle ? 'Büroda güncelle' : 'Büroya ekle'); kutu.appendChild(h);
        const dd = document.createElement('div'); dd.className = 'cu-buro-dosya'; dd.textContent = [v.birimAdi, v.dosyaNo].filter(Boolean).join(' '); kutu.appendChild(dd);
        const sabit = document.createElement('div'); sabit.className = 'cu-buro-sabit';
        sabit.textContent = '✔ Dosya künyesi (birim, numara, tür, durum): her zaman; karttan yazılır, UYAP\'a istek atılmaz.';
        kutu.appendChild(sabit);
        const sk = secimKutulari(kutu), kutular = sk.kutular;
        const not = document.createElement('div'); not.className = 'cu-buro-not';
        not.textContent = 'Seçilenler bu dosya için tek tek UYAP\'tan alınır (her parça birkaç istek). Daha sonra büro penceresinden yeniden güncelleyebilirsiniz.';
        kutu.appendChild(not);
        const durumKutu = document.createElement('div'); durumKutu.className = 'cu-buro-durum'; durumKutu.hidden = true; kutu.appendChild(durumKutu);
        const dug = document.createElement('div'); dug.className = 'cu-buro-dugmeler';
        const vazgec = document.createElement('button'); vazgec.type = 'button'; vazgec.textContent = 'Vazgeç';
        const ekle = document.createElement('button'); ekle.type = 'button'; ekle.className = 'ana'; ekle.textContent = sec.ac ? 'Ekle ve büro penceresini aç' : (sec.guncelle ? 'Güncelle' : 'Büroya ekle');
        dug.appendChild(vazgec); dug.appendChild(ekle); kutu.appendChild(dug);
        const kapat = function() { ort.remove(); document.removeEventListener('keydown', tus, true); };
        const tus = function(ev) { if (ev.key === 'Escape' && !ekle.disabled) { ev.stopPropagation(); kapat(); } };
        document.addEventListener('keydown', tus, true);
        vazgec.addEventListener('click', kapat);
        ort.addEventListener('click', function(ev) { if (ev.target === ort && !ekle.disabled) kapat(); });
        const yaz = function(m, hata) { durumKutu.hidden = false; durumKutu.textContent = m; durumKutu.classList.toggle('hata', !!hata); };
        let acilacak = null;            // iş bitince düğme "Büro penceresini aç" olur
        ekle.addEventListener('click', async function() {
            if (acilacak) { acilacak(); return; }
            const govde = istekGovdesi(kartAlanlari(v), sk.oku());
            ekle.disabled = true; vazgec.disabled = true;
            Object.keys(kutular).forEach(function(a) { kutular[a].disabled = true; });
            yaz('Dosya büroya yazılıyor…');
            const s = durum[anahtar(v)] || (durum[anahtar(v)] = { dosya: undefined, sorgu: null, is: null });
            try {
                const r = await fetch(GT, { method: 'POST', cache: 'no-store', credentials: 'same-origin',
                    headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
                let j = null;
                try { j = await r.json(); } catch (x) {}
                if (!j) throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + '). Program güncel olmayabilir.');
                if (j.error) throw new Error(j.error);
                const t = j.tarama;
                s.is = { id: t.id, t: t };
                tara();
                yokla(s, v, yaz, function(son) {
                    vazgec.disabled = false; vazgec.textContent = 'Kapat';
                    if (son.durum === 'bitti' && sec.ac && s.dosya && window.__cuDosyaPenceresi) {
                        kapat();
                        if (window.__cuGorunurKartiKucult) window.__cuGorunurKartiKucult();
                        window.__cuDosyaPenceresi(s.dosya);
                        return;
                    }
                    if (son.durum === 'bitti') {
                        ekle.textContent = 'Büro penceresini aç';
                        ekle.disabled = false;
                        acilacak = function() {
                            kapat();
                            if (s.dosya && window.__cuDosyaPenceresi) {
                                if (window.__cuGorunurKartiKucult) window.__cuGorunurKartiKucult();
                                window.__cuDosyaPenceresi(s.dosya);
                            }
                        };
                    }
                });
            } catch (x) {
                yaz('Eklenemedi: ' + (x && x.message || x), true);
                vazgec.disabled = false; vazgec.textContent = 'Kapat';
            }
        });
        document.body.appendChild(ort);
        ekle.focus();
    }
    function yokla(s, v, yaz, bitince) {
        const tur = async function() {
            let t = null;
            try {
                const r = await fetch(GT + '/' + encodeURIComponent(s.is.id), { cache: 'no-store', credentials: 'same-origin' });
                const j = await r.json();
                t = j && j.tarama;
                if (!t) throw new Error((j && j.error) || 'İş bulunamadı.');
            } catch (x) {
                yaz('İşin durumu okunamadı: ' + (x && x.message || x), true);
                s.is = null; tara(); bitince({ durum: 'hata' });
                return;
            }
            s.is.t = t;
            tara();
            if (t.durum === 'captcha') yaz((t.captcha && t.captcha.mesaj) || 'UYAP güvenlik doğrulaması istiyor; İcra Takip Süreçleri sayfasından çözüp yeniden deneyin.', true);
            else if (SON.indexOf(t.durum) < 0) yaz(t.mesaj || 'UYAP\'tan alınıyor…');
            if (SON.indexOf(t.durum) < 0) { setTimeout(tur, 1500); return; }
            const rapor = Array.isArray(t.rapor) ? t.rapor.slice(-8).join('\n') : '';
            yaz((t.mesaj || (t.durum === 'bitti' ? 'Tamamlandı.' : 'Durdu.')) + (rapor ? '\n\n' + rapor : ''), t.durum !== 'bitti');
            s.is = null;
            await buroDosyasi(v, true);
            tara();
            if (t.durum === 'bitti') { bildir('Dosya büroya eklendi: ' + [v.birimAdi, v.dosyaNo].filter(Boolean).join(' '), 'tamam'); buroDegisti(); }
            bitince(t);
        };
        setTimeout(tur, 800);
    }

    // Büro veritabanına dosya eklendi: açık İcra sayfaları listelerini yeniler (icra.js "cokluuyap-buro", 12.12.2026).
    let buroKanali = null;
    try { buroKanali = new BroadcastChannel('cokluuyap-buro'); } catch (x) {}
    function buroDegisti() { try { if (buroKanali) buroKanali.postMessage({ tur: 'dosya-eklendi' }); } catch (x) {} }

    // ── Yeni takip: "UYAP'tan alayım mı?" (12.12.2026) ──
    // Kullanıcı isteği: "İcra takibi açtığımda otomatik olarak dosyayı uyaptan almak isteyip istemediğimi sormasını
    // istiyorum." Harcı ödenen takip esas no alınca vekil sunucu yakalar (yeni_takip.rs; UYAP ekranı, MTS / XML / ipotek
    // aynı). Sayfa yalnız ofis bilgisayarına sorar, UYAP'a değil. Kapsam kullanıcı kararıyla sabit: künye, takip türü,
    // taraflar (dosya başına ≈4–6 istek). "Şimdi değil" bir daha sormaz; dosya sonraki "Yeni ve kapanan dosyalar"
    // işinde zaten gelir. Yalnız ana çerçevede, sayfa görünürken.
    // Soru UYAP'ın kendi "Ödeme işlem(ler)i başarıyla gerçekleşti … esas numaralı dosyanız açılmıştır" kutusunun içinde
    // sorulur (kullanıcı 12.12.2026: "ayrı bir kutu çıkmasını değil, ödeme yapıldığında gelen kutucuk ile birlikte tek bir
    // kutucuk olmasını istiyorum"). Ayrı pencere yalnız o kutu tanınamadıysa (ör. başka sekmede ödendi) 15 sn sonra açılır.
    const YT = '/__uyap_agent__/icra_guncelle/yeni_takip';
    const YT_ARALIK = 10000;
    const YT_YEDEK_SN = 15;
    let ytAcik = false;
    async function ytAdaylar() {
        try {
            const r = await fetch(YT, { cache: 'no-store', credentials: 'same-origin' });
            if (r.ok) { const j = await r.json(); if (j && Array.isArray(j.adaylar)) return j.adaylar; }
        } catch (x) {}
        return [];
    }
    async function ytYokla() {
        if (ytAcik || document.hidden) return;
        const a = (await ytAdaylar()).filter(function(x) { return !x.kutuda && (x.yas || 0) >= YT_YEDEK_SN; });
        if (a.length && !ytAcik) ytPenceresi(a);
    }
    // Tek adayı büroya alır; yaz(metin, hata) durum satırını yazar. Dönüş: eklenen dosya (ya da null) ve hata atar.
    async function ytAl(a, yaz) {
        yaz('UYAP\'tan alınıyor…');
        const r = await ytPost('/al', { anahtar: a.anahtar });
        let j = null;
        try { j = await r.json(); } catch (x) {}
        if (!j) throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + '). Program güncel olmayabilir.');
        if (j.error) throw new Error(j.error);
        const t = await ytIzle(j.tarama.id, yaz);
        if (t.durum !== 'bitti') throw new Error(t.mesaj || 'Durdu.');
        return t.dosya || null;
    }

    // UYAP'ın ödeme kutusundaki ileti öğesi: "<strong>daire</strong> - <strong>2026/10552</strong> esas numaralı
    // dosyanız açılmıştır." Metin düğümü iletinin kendisinde durur. `contains(text(),…)` yalnız İLK metin düğümüne
    // bakar ("Ödeme işlem(ler)i…"), o yüzden metin düğümleri ayrı ayrı aranır (12.12.2026 canlı denemede kaçırdı).
    function ytIletiBul() {
        let x = null;
        try {
            x = document.evaluate('//text()[contains(.,"esas numaralı dosyanız")]', document.body, null,
                XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null);
        } catch (e) { return []; }
        const out = [];
        for (let i = 0; i < x.snapshotLength; i++) {
            const m = x.snapshotItem(i).parentElement;
            if (!m || out.indexOf(m) >= 0) continue;
            if (m.closest('.cu-yt-ici') || m.getAttribute('data-cu-yt')) continue;
            if (!m.getClientRects().length) continue;
            out.push(m);
        }
        return out;
    }
    function ytKutuIci() {
        if (document.hidden) return;
        ytIletiBul().forEach(function(m) {
            const no = (m.textContent.match(/(\d{4}\/\d+)\s*esas numaralı/) || [])[1];
            m.setAttribute('data-cu-yt', no || '-');
            if (no) ytKutuyaKoy(m, no);
        });
    }
    async function ytKutuyaKoy(m, no) {
        // Aday, ödeme yanıtı sayfaya ulaşmadan yazılır; yine de kısa bir gecikmeye izin verilir.
        let a = null;
        for (let i = 0; i < 6 && !a; i++) {
            if (i) await new Promise(function(c) { setTimeout(c, 1000); });
            if (!m.isConnected) return;
            a = (await ytAdaylar()).find(function(x) { return x.dosya_no === no; }) || null;
        }
        if (!a || !m.isConnected) return;   // büroda zaten var ya da program görmedi
        stilKur();
        ytPost('/kutuda', { anahtarlar: [a.anahtar] }).catch(function() {});
        const blok = document.createElement('div'); blok.className = 'cu-yt-ici';
        const soru = document.createElement('div'); soru.className = 'cu-yt-soru'; soru.textContent = a.dosya_no + ' numaralı dosyayı UYAP\'tan büroya alayım mı?';
        blok.appendChild(soru);
        if (a.taraflar) { const t = document.createElement('small'); t.className = 'cu-yt-taraf'; t.textContent = a.taraflar; t.title = a.taraflar; blok.appendChild(t); }
        const not = document.createElement('small'); not.className = 'cu-yt-taraf';
        not.textContent = 'Künye, takip türü ve taraflar alınır (yaklaşık 4–6 istek).';
        blok.appendChild(not);
        const durum = document.createElement('div'); durum.className = 'cu-yt-durum'; durum.hidden = true; blok.appendChild(durum);
        const dug = document.createElement('div'); dug.className = 'cu-buro-dugmeler';
        const al = document.createElement('button'); al.type = 'button'; al.className = 'ana'; al.textContent = 'UYAP\'tan al';
        dug.appendChild(al); blok.appendChild(dug);
        // İletinin İÇİNE eklenir: yanına eklenince UYAP kutusunun yan yana dizilen alanında dar bir sütuna sıkışıp kutuyu
        // boydan boya uzatıyordu (12.12.2026 canlı deneme).
        m.appendChild(blok);
        // İleti öğesi de darsa (satır içi / sıkışık), kutunun dışına çıkmadan daha geniş bir üst öğeye taşınır.
        let hedef = m;
        for (let i = 0; i < 4 && blok.getBoundingClientRect().width < 260; i++) {
            const ust = hedef.parentElement;
            if (!ust || ust === document.body || hedef.matches('[role="dialog"],[class*="modal-content"],[class*="dialog"],[class*="popup"]')) break;
            hedef = ust; hedef.appendChild(blok);
        }
        let karar = false, acilacak = null;
        const yaz = function(t, hata) { durum.hidden = false; durum.textContent = t; durum.classList.toggle('hata', !!hata); };
        al.addEventListener('click', async function(ev) {
            ev.preventDefault(); ev.stopPropagation();
            if (acilacak) { acilacak(); return; }
            karar = true; al.disabled = true;
            try {
                const dosya = await ytAl(a, yaz);
                yaz('✓ Büroya eklendi');
                bildir('Yeni takip büroya eklendi: ' + [a.birim_adi, a.dosya_no].filter(Boolean).join(' '), 'tamam'); buroDegisti();
                if (dosya && window.__cuDosyaPenceresi) {
                    al.textContent = 'Büro penceresini aç'; al.disabled = false;
                    acilacak = function() { window.__cuDosyaPenceresi(dosya); };
                } else al.hidden = true;
            } catch (x) {
                yaz('! Alınamadı: ' + (x && x.message || x), true);
                bildir('Yeni takip büroya alınamadı: ' + a.dosya_no, 'hata');
                al.hidden = true;
            }
        });
        // UYAP kutusu cevapsız kapanırsa "Şimdi değil" sayılır (dosya sonraki "Yeni ve kapanan dosyalar" işinde gelir).
        const izle = setInterval(function() {
            if (blok.isConnected && blok.getClientRects().length) return;
            clearInterval(izle);
            if (!karar) ytPost('/sorma', { anahtarlar: [a.anahtar] }).catch(function() {});
        }, 1000);
    }
    function ytPost(uc, govde) {
        return fetch(YT + uc, { method: 'POST', cache: 'no-store', credentials: 'same-origin',
            headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
    }
    // Tek dosya işini bitene dek izler; bitince işin son durumu.
    function ytIzle(id, yaz) {
        return new Promise(function(coz) {
            const tur = async function() {
                let t = null;
                try {
                    const r = await fetch(GT + '/' + encodeURIComponent(id), { cache: 'no-store', credentials: 'same-origin' });
                    const j = await r.json();
                    t = j && j.tarama;
                } catch (x) {}
                if (!t) { coz({ durum: 'hata', mesaj: 'İşin durumu okunamadı.' }); return; }
                if (t.durum === 'captcha') yaz((t.captcha && t.captcha.mesaj) || 'UYAP güvenlik doğrulaması istiyor; İcra Takip Süreçleri sayfasından çözün.', true);
                else if (SON.indexOf(t.durum) < 0) yaz(t.mesaj || 'UYAP\'tan alınıyor…');
                if (SON.indexOf(t.durum) < 0) { setTimeout(tur, 1500); return; }
                coz(t);
            };
            setTimeout(tur, 800);
        });
    }
    function ytPenceresi(adaylar) {
        ytAcik = true;
        stilKur();
        const ort = document.createElement('div');
        ort.className = 'cu-buro-ort';
        const kutu = document.createElement('div');
        kutu.className = 'cu-buro-kutu';
        kutu.setAttribute('role', 'dialog');
        kutu.setAttribute('aria-modal', 'true');
        kutu.setAttribute('aria-label', 'Yeni takip açıldı');
        ort.appendChild(kutu);
        const cok = adaylar.length > 1;
        const h = document.createElement('h3'); h.textContent = cok ? adaylar.length + ' yeni takip açıldı' : 'Yeni takip açıldı'; kutu.appendChild(h);
        const soru = document.createElement('div'); soru.className = 'cu-buro-dosya';
        soru.textContent = cok ? 'Dosyaları UYAP\'tan büroya alayım mı?' : 'Dosyayı UYAP\'tan büroya alayım mı?';
        kutu.appendChild(soru);
        const satirlar = adaylar.map(function(a) {
            const s = document.createElement('div'); s.className = 'cu-yt-satir';
            const b = document.createElement('b'); b.textContent = [a.birim_adi, a.dosya_no].filter(Boolean).join(' ');
            s.appendChild(b);
            if (a.taraflar) { const t = document.createElement('small'); t.textContent = a.taraflar; t.title = a.taraflar; s.appendChild(t); }
            const d = document.createElement('div'); d.className = 'cu-yt-durum'; d.hidden = true; s.appendChild(d);
            kutu.appendChild(s);
            return { a: a, durum: d, dosya: null };
        });
        const sabit = document.createElement('div'); sabit.className = 'cu-buro-not';
        sabit.textContent = 'Künye, takip türü ve taraflar alınır (dosya başına yaklaşık 4–6 istek; sorgu hakkı harcanmaz). Almazsanız dosya sonraki "Yeni ve kapanan dosyalar" işinde gelir.';
        kutu.appendChild(sabit);
        const dug = document.createElement('div'); dug.className = 'cu-buro-dugmeler';
        const sonra = document.createElement('button'); sonra.type = 'button'; sonra.textContent = 'Şimdi değil';
        const al = document.createElement('button'); al.type = 'button'; al.className = 'ana';
        al.textContent = cok ? 'Hepsini UYAP\'tan al (' + adaylar.length + ')' : 'UYAP\'tan al';
        dug.appendChild(sonra); dug.appendChild(al); kutu.appendChild(dug);
        let suruyor = false, acilacak = null;
        const kapat = function() { ort.remove(); document.removeEventListener('keydown', tus, true); ytAcik = false; };
        // Kapatmak "Şimdi değil" demektir (yoksa kutu on saniyede bir yeniden açılırdı); alınamayan dosya da yeniden
        // sorulmaz, kartındaki "Büroya ekle" ile eklenebilir.
        const vazgec = function() {
            if (suruyor) return;
            ytPost('/sorma', { anahtarlar: adaylar.map(function(a) { return a.anahtar; }) }).catch(function() {});
            kapat();
        };
        const tus = function(ev) { if (ev.key === 'Escape') { ev.stopPropagation(); vazgec(); } };
        document.addEventListener('keydown', tus, true);
        sonra.addEventListener('click', vazgec);
        al.addEventListener('click', async function() {
            if (acilacak) { acilacak(); return; }
            suruyor = true; al.disabled = true; sonra.disabled = true;
            let tamam = 0;
            for (const s of satirlar) {
                const yaz = function(m, hata) { s.durum.hidden = false; s.durum.textContent = m; s.durum.classList.toggle('hata', !!hata); };
                try {
                    s.dosya = await ytAl(s.a, yaz);
                    tamam++;
                    yaz('✓ Büroya eklendi');
                } catch (x) {
                    yaz('! Alınamadı: ' + (x && x.message || x), true);
                }
            }
            suruyor = false;
            sonra.disabled = false; sonra.textContent = 'Kapat';
            if (tamam) { bildir(tamam === 1 ? 'Yeni takip büroya eklendi' : tamam + ' yeni takip büroya eklendi', 'tamam'); buroDegisti(); }
            const tek = satirlar.length === 1 && satirlar[0].dosya;
            if (tek && window.__cuDosyaPenceresi) {
                al.textContent = 'Büro penceresini aç'; al.disabled = false;
                acilacak = function() { kapat(); window.__cuDosyaPenceresi(tek); };
                al.focus();
            } else {
                al.hidden = true;
                sonra.focus();
            }
        });
        document.body.appendChild(ort);
        al.focus();
    }
    const anaCerceve = window.__uyapAnaCerceve ? window.__uyapAnaCerceve() : window.top === window;
    if (anaCerceve) {
        setInterval(ytYokla, YT_ARALIK);
        document.addEventListener('visibilitychange', function() { if (!document.hidden) ytYokla(); });
    }
    // Ödeme kutusu hangi çerçevede açılırsa açılsın aranır.
    setInterval(ytKutuIci, 700);

    setInterval(tara, 700);
})();
