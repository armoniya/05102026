# İcra Takip Süreçleri → tablo düzeni (1.12.2026): sahte uçlarla tarayıcı denemesi (Dosya Listesi tablosu üzerinde).
# Uzun hücre alt satıra iner; sütun genişliği tutamakla değişir ve kalıcıdır; çift tık varsayılan; başlık sürüklenip
# taşınır; "Sütunlar ▾" ile gizlenir / ↑↓ ile sıralanır / varsayılana döner; ilk sütunlar dondurulur; üst kaydırma
# çubuğu alttakiyle eşzamanlı; kutu görünen alana sığar. UYAP'a hiçbir istek gitmez.
# Çalıştırma: python araclar/icra_tablo_test.py uyap_core/enjekte/icra.js <çıktı klasörü> uyap_core/enjekte/tema.css
import json, os, sys, urllib.parse
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8")
JS, CIKTI, TEMA = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(CIKTI, exist_ok=True)

UZUN = "ÇOK UZUN ADLI ÖRNEK ALACAKLI BANKASI TÜRK ANONİM ŞİRKETİ İSTANBUL ŞUBESİ VE BAĞLI KURULUŞLARI"


def satir(i):
    return {"dosya": i, "birim": "İzmir %d. İcra Dairesi" % (i % 9 + 1), "dosya_no": "2026/%d" % (100 + i), "dosya_turu": "İcra Dosyası", "dosya_tur": "İcra Dosyası",
            "alacaklilar": [UZUN if i == 1 else "X BANKASI A.Ş."], "borclular": ["AHMET YILMAZ"], "rol": "alacakli", "rol_etiket": "Alacaklı vekili",
            "rol_taraflar": [], "takip_turu": "İlamsız", "takip_yolu": "Genel Haciz Yoluyla", "takip_sekli": "Örnek 7", "acilis_tarihi": "2026-01-0%d" % (i % 9 + 1),
            "acik": True, "durum": "Açık", "kapanis_tarihi": None, "kapanis_sebebi": "", "mts_kaynakli": False, "yil": 2026}


SATIRLAR = [satir(i) for i in range(1, 31)]
ISTEKLER = []


def karsila(route):
    u = urllib.parse.urlparse(route.request.url)
    uc = u.path.split("/__cu__/veri/")[1]
    ISTEKLER.append((route.request.method, uc, dict(urllib.parse.parse_qsl(u.query)), json.loads(route.request.post_data or "null")))
    if uc == "dosyalar_kimlikleri":
        veri = [x["dosya"] for x in SATIRLAR]
    elif uc == "dosyalar_istek":
        g = json.loads(route.request.post_data or "{}") or {}
        n = len(g.get("secim") or SATIRLAR)
        veri = {"dosya": n, "hedef": n, "istek": n * 2, "sure_sn": n * 6, "taraf_tum": n, "taraf_kimliksiz": 0, "takip": 0, "liste": 0, "liste_zamani": None}
    elif uc == "dosyalar":
        veri = {"toplam": len(SATIRLAR), "sayfa": 1, "boyut": 100, "satirlar": SATIRLAR, "secenekler": {}, "secenek_siniri": 300,
                "avukat_bilinmiyor": False, "genel_toplam": len(SATIRLAR)}
    elif uc == "listeler":
        veri = []
    elif uc == "ozet":
        veri = {"borclu": 0, "acik_icra_dosya": 30, "icra_dosya": 30, "asamalar": [], "birimler": []}
    else:
        veri = None
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"ok": True, "veri": veri}))


SAYFA = """<!doctype html><html lang=tr data-cu-tema=armonia><head><meta charset=utf-8></head>
<body style="margin:0"><div id=av-sidebar-wrapper style="position:fixed;left:0;top:60px;width:220px;bottom:0"><div class=sidebar-top-part></div></div>
<div id=page-content-wrapper style="margin-left:220px;height:100vh"></div></body></html>"""
KUTU = "#cu-icra .i-dl-kutu[data-tablo=dosyalar]"
TABLO = KUTU + " > table"


def basliklar(s):
    return s.eval_on_selector_all(TABLO + " thead th:not(.i-gizli):not(.sec)", "x => x.map(t => t.getAttribute('data-tk'))")


def genislik(s, k):
    return s.evaluate("(k) => parseFloat(document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar] > table > colgroup > col[data-tk=\"' + k + '\"]').style.width)", k)


with sync_playwright() as p:
    b = p.chromium.launch()
    s = b.new_page(viewport={"width": 1366, "height": 728}, locale="tr-TR")
    hatalar = []
    s.on("pageerror", lambda x: hatalar.append(str(x)))
    s.route("**/__cu__/veri/**", karsila)
    s.route("**/__uyap_agent__/icra_guncelle**", lambda r: r.fulfill(status=200, content_type="application/json", body=json.dumps({"tarama": None})))
    s.route("http://sahte.test/", lambda r: r.fulfill(status=200, content_type="text/html", body=SAYFA))

    def ac():
        s.goto("http://sahte.test/")
        s.add_style_tag(path=TEMA)
        s.add_script_tag(path=JS)
        s.evaluate("window.__cuIcraTakipAc()")
        s.wait_for_selector(TABLO + ".i-sar tbody tr")

    ac()
    s.evaluate("localStorage.removeItem('cu-tablo:dosyalar')")
    ilk = basliklar(s)
    assert ilk[:3] == ["İcra Dairesi", "Dosya No", "Dosya Türü"], ilk

    # 1) Uzun hücre alt satıra iner; sütun en çok 260 px
    w_alacakli = genislik(s, "Alacaklı")
    assert w_alacakli <= 260, w_alacakli
    yuk = s.evaluate("() => { const t = document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar] > table'); const r = t.querySelectorAll('tbody tr'); return [r[0].offsetHeight, r[1].offsetHeight]; }")
    assert yuk[0] > yuk[1] + 10, "uzun alacaklı satırı alt satıra inmeli: %s" % yuk
    s.screenshot(path=os.path.join(CIKTI, "tb1_sarma.png"))

    # 2) Dondurma: İcra Dairesi ve Dosya No sticky, sağa kayınca yerinde
    don = s.eval_on_selector_all(TABLO + " thead th.i-dondur", "x => x.map(t => t.getAttribute('data-tk'))")
    assert don == ["__sec", "İcra Dairesi", "Dosya No"], don
    s.set_viewport_size({"width": 1000, "height": 728})
    s.wait_for_timeout(300)
    s.evaluate("document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar]').scrollLeft = 400")
    s.wait_for_timeout(100)
    sol = s.evaluate("() => { const k = document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar]'); const th = k.querySelector('th[data-tk=\"Dosya No\"]'); return [th.getBoundingClientRect().left - k.getBoundingClientRect().left, k.scrollLeft]; }")
    assert sol[1] > 100 and 0 <= sol[0] < 300, "dondurulan sütun yerinde kalmalı: %s" % sol
    # Üst kaydırma çubuğu eşzamanlı
    ust = s.evaluate("() => document.querySelector('#cu-icra .i-ust-kaydir').scrollLeft")
    assert abs(ust - sol[1]) < 2, (ust, sol)
    s.evaluate("document.querySelector('#cu-icra .i-ust-kaydir').scrollLeft = 50")
    s.wait_for_timeout(100)
    assert abs(s.evaluate("document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar]').scrollLeft") - 50) < 2
    s.screenshot(path=os.path.join(CIKTI, "tb2_dondurma.png"))
    s.evaluate("document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar]').scrollLeft = 0")
    s.set_viewport_size({"width": 1366, "height": 728})
    s.wait_for_timeout(300)
    # Kutu görünen alana sığar
    kutu_y = s.evaluate("() => [document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar]').getBoundingClientRect().height, document.querySelector('#cu-icra .i-ana').clientHeight]")
    assert kutu_y[0] <= kutu_y[1], kutu_y

    # 3) Genişlik: tutamağı sürükle → kalıcı; çift tık → varsayılan
    w0 = genislik(s, "Dosya Türü")
    tut = s.locator(TABLO + " thead th[data-tk='Dosya Türü'] .i-sutun-tut")
    kutu = tut.bounding_box()
    s.mouse.move(kutu["x"] + 3, kutu["y"] + 10)
    s.mouse.down()
    s.mouse.move(kutu["x"] + 83, kutu["y"] + 10, steps=6)
    s.mouse.up()
    s.wait_for_timeout(100)
    w1 = genislik(s, "Dosya Türü")
    assert abs(w1 - (w0 + 80)) <= 3, (w0, w1)
    kayit = json.loads(s.evaluate("localStorage.getItem('cu-tablo:dosyalar')"))
    assert abs(kayit["gen"]["Dosya Türü"] - w1) <= 1, kayit
    # Sıralama tıklaması tetiklenmemeli (tutamak tıklaması başlığa gitmez)
    assert s.locator("#cu-icra .i-dlp").count() == 0, "tutamak süzgeç penceresini açmamalı"

    # 4) Taşıma: "Borçlu" başlığını "Dosya Türü"nün önüne sürükle
    s.drag_and_drop(TABLO + " thead th[data-tk='Borçlu']", TABLO + " thead th[data-tk='Dosya Türü']",
                    target_position={"x": 5, "y": 10})
    s.wait_for_timeout(150)
    yeni = basliklar(s)
    assert yeni.index("Borçlu") == yeni.index("Dosya Türü") - 1, yeni
    hucre = s.eval_on_selector(TABLO + " tbody tr:first-child", "tr => Array.from(tr.cells).map(c => c.getAttribute('data-tk')).filter(k => k !== '__sec')")
    assert hucre[:len(yeni)] == yeni, "gövde hücreleri başlıkla aynı sırada olmalı: %s / %s" % (hucre, yeni)

    # 5) Yeniden açınca ayarlar kalır
    ac()
    assert basliklar(s) == yeni and abs(genislik(s, "Dosya Türü") - w1) <= 1

    # 6) Sütunlar menüsü: gizle, ↑ ile taşı, varsayılana dön
    s.click("#cu-icra .i-sutun-dugme")
    s.wait_for_selector("#cu-icra .i-sutun-menu")
    s.uncheck("#cu-icra .i-sutun-satir[data-sutun='Takip Şekli'] input")
    assert "Takip Şekli" not in basliklar(s)
    s.click("#cu-icra .i-sutun-satir[data-sutun='Alacaklı'] .yukari")
    b2 = basliklar(s)
    assert b2.index("Alacaklı") < yeni.index("Alacaklı"), (b2, yeni)
    s.screenshot(path=os.path.join(CIKTI, "tb3_sutun_menusu.png"))
    s.click("#cu-icra .i-sutun-menu button:has-text('Varsayılana dön')")
    s.wait_for_selector(TABLO + ".i-sar tbody tr")
    s.wait_for_timeout(150)
    assert basliklar(s) == ilk, basliklar(s)
    assert s.evaluate("localStorage.getItem('cu-tablo:dosyalar')") is None
    # Çift tık: varsayılan genişlik
    w_def = genislik(s, "Dosya Türü")
    tut = s.locator(TABLO + " thead th[data-tk='Dosya Türü'] .i-sutun-tut")
    kutu = tut.bounding_box()
    s.mouse.move(kutu["x"] + 3, kutu["y"] + 10); s.mouse.down(); s.mouse.move(kutu["x"] + 60, kutu["y"] + 10, steps=4); s.mouse.up()
    assert genislik(s, "Dosya Türü") > w_def + 40
    tut.dblclick()
    s.wait_for_timeout(100)
    assert abs(genislik(s, "Dosya Türü") - w_def) <= 1, (genislik(s, "Dosya Türü"), w_def)

    # 7) Seçim ve liste düğmeleri (1.12.2026): kutu işaretliyse "Seçili N…", değilse "Süzgeçtekileri…"
    liste_dugmeleri = lambda: s.eval_on_selector_all("#cu-icra .i-liste-cubuk button", "x => x.map(b => b.textContent)")
    assert "Süzgeçtekileri listeye ekle…" in liste_dugmeleri() and "Süzgeçtekileri listeden çıkar…" in liste_dugmeleri(), liste_dugmeleri()
    s.check(TABLO + " tbody tr:first-child input.i-dosya-sec")
    s.wait_for_timeout(100)
    assert "Seçili 1 dosyayı listeye ekle…" in liste_dugmeleri() and "Seçili 1 dosyayı listeden çıkar…" in liste_dugmeleri(), liste_dugmeleri()
    assert "1 dosya seçili" in s.inner_text("#cu-icra .i-secim-sayi")
    # Satıra tıklama dosya kartını açar, kutuya tıklama açmaz
    assert not any(x[1] == "dosya" for x in ISTEKLER), "kutu tıklaması dosyayı açmamalı"
    # Seçim varken toplu işin tahmini yalnız seçili dosyalarla (POST + secim)
    s.click("#cu-icra .i-is-grubu button:has-text('Eksik taraflar')")
    s.wait_for_timeout(300)
    ist = [x for x in ISTEKLER if x[1] == "dosyalar_istek"][-1]
    assert ist[0] == "POST" and ist[3] == {"secim": [1]} and ist[2].get("mod") == "taraf", ist
    assert "Seçili 1 dosyadan" in s.inner_text("#cu-icra") or "seçili 1 dosya" in s.inner_text("#cu-icra"), "plan kutusu seçimi söylemeli"
    s.screenshot(path=os.path.join(CIKTI, "tb4_secim.png"))
    # Sayfa başlığındaki kutu sayfayı seçer; "Süzgeçteki N dosyayı seç" bütün sayfaları
    s.click("#cu-icra .i-secim-birak")
    s.wait_for_timeout(100)
    assert "Süzgeçtekileri listeye ekle…" in liste_dugmeleri()
    print("SEÇİM ÇUBUKLARI:", s.eval_on_selector_all("#cu-icra .i-secim", "x => x.map(b => b.innerText)"))
    s.click("#cu-icra .i-secim button:has-text('Süzgeçteki 30 dosya seç')")
    s.wait_for_timeout(200)
    assert "30 dosya seçili" in s.inner_text("#cu-icra .i-secim-sayi") and "Seçili 30 dosyayı listeye ekle…" in liste_dugmeleri()
    s.click("#cu-icra .i-secim-birak")

    # 8) Telefon (390 px, mobil kip): kart görünümü, yana taşma yok, seçim kartın başında, gizlenen sütun kartta da yok
    s.evaluate("localStorage.removeItem('cu-tablo:dosyalar')")
    s.set_viewport_size({"width": 390, "height": 844})
    s.evaluate("document.documentElement.classList.add('cu-dar', 'cu-mobil')")
    s.click("#cu-icra .i-sekmeler button:has-text('Tebligatlar')")
    s.click("#cu-icra .i-sekmeler button:has-text('Dosya Listesi')")
    s.wait_for_selector(TABLO + " tbody tr")
    s.wait_for_timeout(300)
    olc = s.evaluate("""() => ({ tasma: document.documentElement.scrollWidth - innerWidth,
        kutu: document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar] tbody tr').getBoundingClientRect().right - document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar]').getBoundingClientRect().right,
        sarma: getComputedStyle(document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar] tbody tr td.tek')).whiteSpace,
        ilk: getComputedStyle(document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar] tbody tr td.sec')).order,
        tr: getComputedStyle(document.querySelector('#cu-icra .i-dl-kutu[data-tablo=dosyalar] tbody tr')).display,
        ust: document.querySelectorAll('#cu-icra .i-ust-kaydir').length, sutun: document.querySelectorAll('#cu-icra .i-sutun-dugme').length })""")
    s.screenshot(path=os.path.join(CIKTI, "tb5_telefon.png"))
    assert olc["tasma"] <= 0 and olc["kutu"] <= 1 and olc["tr"] == "flex" and olc["sarma"] == "normal" and olc["ilk"] == "-3" and olc["ust"] == 0 and olc["sutun"] == 1, olc
    s.screenshot(path=os.path.join(CIKTI, "tb5_telefon.png"))
    s.click("#cu-icra .i-sutun-dugme")
    s.uncheck("#cu-icra .i-sutun-satir[data-sutun='Takip Yolu'] input")
    gorunur = s.evaluate("() => Array.from(document.querySelectorAll('#cu-icra .i-dl-kutu[data-tablo=dosyalar] tbody tr:first-child td')).filter(t => getComputedStyle(t).display !== 'none').map(t => t.getAttribute('data-tk'))")
    assert "Takip Yolu" not in gorunur and "Dosya No" in gorunur, gorunur
    s.evaluate("localStorage.removeItem('cu-tablo:dosyalar')")
    assert not hatalar, hatalar
    b.close()
print("Tablo düzeni tarayıcı denemesi geçti")
