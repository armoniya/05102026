# Ana sayfa → birim seçmeden veritabanında dosya arama (1.12.2026): sahte uçlarla tarayıcı denemesi. Sonuç penceresi,
# sütun süzgeci / sıralama, "Dosya görüntüle" (icra → dosya penceremiz, hukuk → UYAP kartı), tek sonuç, boş sonuç,
# birim seçiliyken UYAP yanıt vermeyince veritabanına düşme; 9 temada yazı / zemin karşıtlığı; 1366×768 ve telefon.
# UYAP'a hiçbir istek gitmez.
# Çalıştırma: python araclar/ana_sayfa_vt_arama_test.py uyap_core/enjekte/anasayfa.js <çıktı klasörü> uyap_core/enjekte/tema.css
import json, os, sys, urllib.parse
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8")
JS, CIKTI, TEMA = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(CIKTI, exist_ok=True)


def sonuc(i, yargi, icra, birim, mahkeme, no, acik, taraflar):
    return {"id": i, "yargi": yargi, "icra": icra, "birim": birim, "mahkeme": mahkeme, "dosya_no": no, "acik": acik,
            "durum": "Açık" if acik else "Kapalı", "tur": "", "taraf_bilgisi": bool(taraflar), "taraflar": taraflar,
            "uyap": {"birimId": "100%d" % i, "birimAdi": mahkeme, "dosyaNo": no}}


T = lambda rol, ad, *v: {"rol": rol, "ad": ad, "vekiller": list(v), "eski": False}
UC = [
    sonuc(1, "İcra", True, "İCRA DAİRESİ", "İzmir 10. İcra Dairesi", "2024/9001", True,
          [T("Alacaklı", "ÖRNEK BANKASI A.Ş.", "AYŞE KAYA", "MEHMET DEMİR"), T("Borçlu", "ŞÜKRÜ ÇAĞLAR")]),
    sonuc(2, "Hukuk", False, "ASLİYE HUKUK MAHKEMESİ", "Salihli 2. Asliye Hukuk Mahkemesi", "2024/9001", False,
          [T("Davacı", "ALİ VELİ", "AYŞE KAYA"), T("Davalı", "ZEYNEP ÖZ")]),
    sonuc(3, "İcra", True, "İCRA DAİRESİ", "Manisa 1. İcra Dairesi", "2024/9001", False, []),
]
istekler = []
uyap_istekleri = []
UYAP_ACIK = {"v": False}
# Birim seçiliyken UYAP'ın döndürdüğü üç dosya (01.12.2026): ikisi büroda kayıtlı (İzmir taraflı, Manisa tarafsız), biri değil.
UK = lambda i, mah, durum_kod: {"dosyaId": "uyap-%d" % i, "dosyaNo": "2024/9001", "birimId": "20%d" % i, "birimAdi": mah, "dosyaTurKod": 35,
                                "dosyaTur": "İcra Dosyası", "dosyaDurum": "Açık" if durum_kod == 0 else "Kapalı", "dosyaDurumKod": durum_kod, "birimTuru3": "2"}
UYAP_KAYITLAR = [UK(1, "İzmir 10. İcra Dairesi", 0), UK(2, "Manisa 1. İcra Dairesi", 0), UK(3, "Ödemiş İcra Dairesi", 0)]


def yolla(route):
    u = urllib.parse.urlparse(route.request.url)
    if u.path == "/":
        route.fulfill(content_type="text/html; charset=utf-8", body=SAYFA)
    elif u.path == "/anasayfa.js":
        route.fulfill(content_type="application/javascript; charset=utf-8", body=open(JS, encoding="utf-8").read())
    elif u.path == "/__cu__/veri/dosya_ara":
        q = urllib.parse.parse_qs(u.query).get("q", [""])[0]
        istekler.append(q)
        if "tek" in q:
            l = UC[:1]
        elif "yok" in q:
            l = []
        else:
            l = UC
        route.fulfill(content_type="application/json", body=json.dumps({"ok": True, "veri": {"sonuclar": l, "fazla": False}}))
    elif u.path.endswith(".ajx") and UYAP_ACIK["v"]:
        uyap_istekleri.append(u.path)
        if u.path.endswith("search_phrase_detayli.ajx"):
            route.fulfill(content_type="application/json", body=json.dumps([UYAP_KAYITLAR, 3]))
        else:
            route.fulfill(content_type="application/json", body="[]")
    elif u.path.endswith(".ajx"):
        route.abort()          # UYAP kapalı
    else:
        route.fulfill(status=404, body="")


SAYFA = """<!doctype html><html><head><meta charset="utf-8"><style>%s</style></head><body>
<div class="u-navbar" style="background:#24377f;height:60px"></div>
<div id="page-content-wrapper"><div class="dash-back" style="z-index:-1"></div>
<div class="search-area"><div class="row"><div><div id="searchId"><input></div></div></div></div>
<div class="container mt-5"><div class="row"></div></div></div>
<script>
window.__uyapSorgu = { KISAYOLLAR: [['İcra', [['İcra Dairesi', '2', 'icra dairesi']]]],
  kucuk: function(x){ return String(x||'').replace(/[İI]/g,'i').replace(/ı/g,'i').replace(/[Şş]/g,'s').replace(/[Ğğ]/g,'g').replace(/[Üü]/g,'u').replace(/[Öö]/g,'o').replace(/[Çç]/g,'c').toLowerCase(); },
  birimListesiGetir: async function(){ return [{ kod: 'İcra Dairesi', tablo: '1101' }]; },
  birimBul: function(l){ return l[0]; } };
window.acilanPencere = null; window.acilanKart = null;
window.__cuDosyaPenceresi = function(id){ window.acilanPencere = id; };
window.__uyapTazeKart = async function(k){ return { dosyaId: 'taze-' + k.birimId, dosyaNo: k.dosyaNo }; };
window.__uyapKartiAcDogrudan = function(t){ window.acilanKart = t.dosyaId; return true; };
</script><script src="/anasayfa.js"></script></body></html>"""


def main():
    js = open(JS, encoding="utf-8").read()
    global SAYFA
    SAYFA = SAYFA % open(TEMA, encoding="utf-8").read()
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = b.new_page(viewport={"width": 1366, "height": 768})
        pg.route("http://test.local/**", yolla)
        pg.goto("http://test.local/")
        pg.wait_for_selector(".cu-ana-no", timeout=5000)
        hatalar = []
        pg.on("pageerror", lambda e: hatalar.append(str(e)))

        # 1) Birim yok: numara → veritabanı, 3 sonuç → pencere
        pg.fill(".cu-ana-no", "2024/9001")
        pg.click(".cu-ana-dugme")
        pg.wait_for_selector(".cu-dap", timeout=5000)
        assert istekler[-1] == "2024/9001", istekler
        assert pg.locator(".cu-dap tbody tr").count() == 3
        assert "3 dosya bulundu" in pg.inner_text(".cu-dap-bas h2")
        basliklar = pg.eval_on_selector_all(".cu-dap th .cu-dap-sir", "l => l.map(x => x.textContent)")
        assert basliklar == ["Yargı Türü", "Birim", "Mahkeme", "Dosya No", "Durum", "Taraflar (vekilleriyle)"], basliklar
        ilk = pg.inner_text(".cu-dap tbody tr:first-child")
        assert "Vekil: AYŞE KAYA, MEHMET DEMİR" in ilk and "Borçlu" in ilk, ilk
        assert "Taraf bilgisi henüz alınmamış" in pg.inner_text(".cu-dap tbody tr:nth-child(3)")
        pg.screenshot(path=os.path.join(CIKTI, "pencere_1366.png"))
        # Pencere ekrana sığar
        r = pg.eval_on_selector(".cu-dap", "x => { const b = x.getBoundingClientRect(); return [b.top, b.bottom, b.left, b.right]; }")
        assert r[0] >= 0 and r[1] <= 768 and r[2] >= 0 and r[3] <= 1366, r

        # 2) Süzgeç (Türkçe harf duyarsız) ve sıralama
        pg.fill(".cu-dap th:nth-child(3) input", "salihli")
        assert pg.locator(".cu-dap tbody tr").count() == 1
        assert "süzgeçte 1" in pg.inner_text(".cu-dap-bas h2")
        pg.fill(".cu-dap th:nth-child(3) input", "")
        pg.fill(".cu-dap th:nth-child(6) input", "sukru caglar")
        assert pg.locator(".cu-dap tbody tr").count() == 1
        pg.fill(".cu-dap th:nth-child(6) input", "")
        pg.click(".cu-dap th:nth-child(3) .cu-dap-sir")
        mah = pg.eval_on_selector_all(".cu-dap tbody td.mah", "l => l.map(x => x.textContent)")
        assert mah == ["İzmir 10. İcra Dairesi", "Manisa 1. İcra Dairesi", "Salihli 2. Asliye Hukuk Mahkemesi"], mah
        pg.click(".cu-dap th:nth-child(3) .cu-dap-sir")
        assert pg.eval_on_selector(".cu-dap tbody td.mah", "x => x.textContent") == "Salihli 2. Asliye Hukuk Mahkemesi"
        assert "▼" in pg.inner_text(".cu-dap th:nth-child(3) .cu-dap-sir")

        # 3) Temalar: yazı / zemin karşıtlığı (pencere öğeleri)
        olc = """() => { const cv = document.createElement('canvas').getContext('2d');
          const rgb = c => { cv.clearRect(0,0,1,1); cv.fillStyle = 'rgba(0,0,0,0)'; cv.fillStyle = c; cv.fillRect(0,0,1,1); const d = cv.getImageData(0,0,1,1).data; return [d[0],d[1],d[2],d[3]/255]; };
          const L = a => { const f = v => { v/=255; return v <= .03928 ? v/12.92 : Math.pow((v+.055)/1.055, 2.4); }; return .2126*f(a[0]) + .7152*f(a[1]) + .0722*f(a[2]); };
          const zem = el => { let ust = [255,255,255]; const yigin = []; for (let x = el; x; x = x.parentElement) yigin.push(rgb(getComputedStyle(x).backgroundColor));
            for (let i = yigin.length - 1; i >= 0; i--) { const a = yigin[i]; ust = ust.map((u, j) => a[j]*a[3] + u*(1-a[3])); } return ust; };
          const out = []; document.querySelectorAll('.cu-dap h2, .cu-dap p, .cu-dap th .cu-dap-sir, .cu-dap td, .cu-dap .t b, .cu-dap .vk, .cu-dap .cip, .cu-dap-gor, .cu-dap-ayak, .cu-dap-kapat, .cu-dap .silik').forEach(el => {
            if (!el.offsetParent) return; const y = rgb(getComputedStyle(el).color), z = zem(el); const a = L(y), b = L(z);
            out.push([(Math.max(a,b)+.05)/(Math.min(a,b)+.05), el.className || el.tagName, el.textContent.slice(0, 18)]); });
          out.sort((x, y) => x[0] - y[0]); return out.slice(0, 2); }"""
        en_dusuk = 99
        for tema in ["uyap", "armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "koyu"]:
            pg.evaluate("""t => { const h = document.documentElement; h.setAttribute('data-cu-tema', t);
                if (t === 'koyu' || t === 'uyap') h.removeAttribute('data-cu-deri'); else h.setAttribute('data-cu-deri', '');
                h.setAttribute('data-theme', t === 'koyu' ? 'dark' : 'light'); }""", tema)
            d = pg.evaluate(olc)
            print("  en düşük karşıtlık %-10s %5.2f  %s" % (tema, d[0][0], d[0][1:]))
            en_dusuk = min(en_dusuk, d[0][0])
            assert d[0][0] >= 4.5, (tema, d)
            if tema in ("koyu", "gunes"):
                pg.screenshot(path=os.path.join(CIKTI, "pencere_%s.png" % tema))
        pg.evaluate("() => { const h = document.documentElement; h.setAttribute('data-cu-tema', 'armonia'); h.setAttribute('data-cu-deri', ''); h.setAttribute('data-theme', 'light'); }")

        # 4) Dosya görüntüle: hukuk → UYAP kartı (taze kimlik), icra → dosya penceremiz; pencere kapanır
        satir = pg.locator(".cu-dap tbody tr", has_text="Salihli")
        satir.locator(".cu-dap-gor").click()
        pg.wait_for_function("() => window.acilanKart")
        assert pg.evaluate("window.acilanKart") == "taze-1002"
        assert pg.locator(".cu-dap").count() == 0
        pg.click(".cu-ana-dugme")
        pg.wait_for_selector(".cu-dap")
        pg.locator(".cu-dap tbody tr", has_text="İzmir 10.").locator(".cu-dap-gor").click()
        assert pg.evaluate("window.acilanPencere") == 1 and pg.locator(".cu-dap").count() == 0
        # Esc kapatır
        pg.click(".cu-ana-dugme")
        pg.wait_for_selector(".cu-dap")
        pg.keyboard.press("Escape")
        assert pg.locator(".cu-dap").count() == 0

        # 5) Taraf adı, tek sonuç → doğrudan açılır; sonuç yok → ileti
        pg.evaluate("window.acilanPencere = null")
        pg.fill(".cu-ana-no", "tek ŞÜKRÜ")
        pg.press(".cu-ana-no", "Enter")
        pg.wait_for_function("() => window.acilanPencere === 1")
        assert pg.locator(".cu-dap").count() == 0
        pg.fill(".cu-ana-no", "yok kimse")
        pg.click(".cu-ana-dugme")
        pg.wait_for_function("() => /bulunamadı/.test(document.querySelector('.cu-ana-mesaj').textContent)")

        # 6) Birim seçili, UYAP yanıt vermiyor → aynı arama veritabanında (mahkeme adı + numara)
        pg.select_option(".cu-ana-sec.tur", "2")
        pg.wait_for_function("() => document.querySelector('.cu-ana-sec.birim').options.length > 1")
        pg.select_option(".cu-ana-sec.birim", "1101")
        pg.fill(".cu-ana-no", "2024/9001")
        pg.click(".cu-ana-dugme")
        pg.wait_for_selector(".cu-dap", timeout=5000)
        assert istekler[-1] == "2024/9001", istekler
        assert "UYAP yanıt vermedi" in pg.inner_text(".cu-ana-mesaj")
        pg.keyboard.press("Escape")

        # 6b) Birim seçili, UYAP birden çok dosya döndürüyor → UYAP'ın Dosya Sorgulama listesi DEĞİL, aynı pencere
        #     (kullanıcı isteği 01.12.2026); taraflar büro veritabanından, UYAP'a tek istek (arama).
        UYAP_ACIK["v"] = True
        del uyap_istekleri[:]
        pg.evaluate("window.acilanPencere = null; window.acilanKart = null; window.__tazeKartCagrildi = 0;"
                    "const _t = window.__uyapTazeKart; window.__uyapTazeKart = async k => { window.__tazeKartCagrildi++; return _t(k); }; 0")
        pg.click(".cu-ana-dugme")
        pg.wait_for_selector(".cu-dap", timeout=5000)
        assert "/dosya-sorgulama" not in pg.url, pg.url
        assert pg.locator(".cu-dap tbody tr").count() == 3
        assert "3 dosya bulundu" in pg.inner_text(".cu-dap-bas h2")
        izmir = pg.inner_text(".cu-dap tbody tr:has-text('İzmir 10.')")
        assert "ŞÜKRÜ ÇAĞLAR" in izmir and "Vekil: AYŞE KAYA" in izmir, izmir
        assert "Taraf bilgisi henüz alınmamış" in pg.inner_text(".cu-dap tbody tr:has-text('Ödemiş')")
        ayak = pg.inner_text(".cu-dap-ayak")
        assert "UYAP'ta İcra Dairesi biriminde, açık dosyalarda arandı" in ayak, ayak
        assert [x for x in uyap_istekleri if "search_phrase" in x] == ["/search_phrase_detayli.ajx"], uyap_istekleri
        pg.screenshot(path=os.path.join(CIKTI, "pencere_uyap_birimli.png"))
        # Büroda kayıtlı icra dosyası → bizim dosya penceremiz
        pg.locator(".cu-dap tbody tr", has_text="İzmir 10.").locator(".cu-dap-gor").click()
        assert pg.evaluate("window.acilanPencere") == 1 and pg.locator(".cu-dap").count() == 0
        # Büroda olmayan dosya → UYAP kartı, UYAP'ın az önce verdiği kimlikle (ek istek yok)
        pg.click(".cu-ana-dugme")
        pg.wait_for_selector(".cu-dap")
        pg.locator(".cu-dap tbody tr", has_text="Ödemiş").locator(".cu-dap-gor").click()
        pg.wait_for_function("() => window.acilanKart")
        assert pg.evaluate("window.acilanKart") == "uyap-3" and pg.evaluate("window.__tazeKartCagrildi") == 0
        UYAP_ACIK["v"] = False

        # 7) Telefon: kartlar, yatay taşma yok
        pg.set_viewport_size({"width": 390, "height": 760})
        pg.select_option(".cu-ana-sec.tur", "")
        pg.fill(".cu-ana-no", "2024/9001")
        pg.click(".cu-ana-dugme")
        pg.wait_for_selector(".cu-dap")
        tasma = pg.evaluate("() => { const k = document.querySelector('.cu-dap-govde'); return [k.scrollWidth, k.clientWidth, document.querySelector('.cu-dap').getBoundingClientRect().right]; }")
        assert tasma[0] <= tasma[1] + 1 and tasma[2] <= 390, tasma
        assert pg.eval_on_selector(".cu-dap thead", "x => getComputedStyle(x).display") == "none"
        pg.screenshot(path=os.path.join(CIKTI, "pencere_telefon.png"))
        assert not hatalar, hatalar
        b.close()
    print("Ana sayfa veritabanı araması tarayıcı denemesi geçti: %d arama isteği, en düşük karşıtlık %.2f" % (len(istekler), en_dusuk))


main()
