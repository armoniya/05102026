# İcra Takip Süreçleri → Tebligatlar sekmesi: sahte uçlarla tarayıcı denemesi (29.11.2026).
# "Tebligatları UYAP'tan al…" (önce plan: kapsam, istek sayısı, süre; sonra "Başlat"), seçim / süzgeç kapsamı, seçim
# çubuğu, boş durum, "Tanınmayan türler…" penceresi; ardından araç çubuğundaki yeni öğelerin (iş grubu etiketi, plan
# kutusu, seçim notu) bütün temalarda yazı / zemin karşıtlığı. UYAP'a hiçbir istek gitmez.
# Çalıştırma: python araclar/icra_tebligatlar_test.py uyap_core/enjekte/icra.js <çıktı klasörü> uyap_core/enjekte/tema.css
import json, os, sys, urllib.parse
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8")
JS, CIKTI, TEMA = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(CIKTI, exist_ok=True)

GRUPLAR = [("Ödeme / İcra Emri", 2), ("Banka", 2)]


def teb(i, dosya, birim, no, borclu, grup, tur, barkod, ptt="", mazbata=False, elektronik=False):
    return {"id": i, "dosya": dosya, "birim": birim, "dosya_no": no, "acik": True, "dosya_durumu": "Açık", "dosya_tur": "İcra Dosyası",
            "rol_etiket": "Alacaklı vekili", "takip": "Örnek 7", "alacakli": "ÖRNEK BANKASI A.Ş.", "borclu": borclu, "muhatap_etiket": "Borçlu",
            "barkod": barkod, "elektronik": elektronik, "grup": grup, "tur": tur, "zarf_icerigi": "", "haciz_turu": "", "haciz_sirasi": None,
            "evrak_tarihi": "10.11.2026", "ptt_durumu": ptt, "son_islem_tarihi": "14.11.2026" if ptt else "", "teslim_sekli": "",
            "mazbata_var": mazbata, "mazbata": "", "yeniden": False, "kesinlesme": "", "kesinlesme_neden": ""}


SATIRLAR = [
    teb(1, 1, "İzmir 3. İcra Dairesi", "2026/4411", "AYŞE YILDIZ", "Ödeme / İcra Emri", "Ödeme Emri", "2780012345678", "TESLİM EDİLDİ", True),
    teb(2, 1, "İzmir 3. İcra Dairesi", "2026/4411", "ÖRNEK BANKASI", "Banka", "Banka (Haciz İhbarnamesi)", "", "", False, True),
    teb(3, 2, "Manisa 2. İcra Dairesi", "2025/2210", "MURAT AYDIN", "Ödeme / İcra Emri", "Ödeme Emri", "2780012345679"),
    teb(4, 3, "İzmir 7. İcra Dairesi", "2024/9950", "ÖRNEK BANKASI", "Banka", "Banka (Haciz İhbarnamesi)", "2780012345680"),
]
SUZGEC_ANAHTARLARI = ["birim", "dosya_no", "dosya_tur", "rol", "takip", "alacakli", "borclu", "muhatap", "barkod", "grup", "tur", "haciz", "teblig",
                      "teslim", "mazbata", "yeniden", "elektronik", "kesinlesme"]
SORGULAR, POSTLAR, TAHMINLER = [], [], []
TARAMA = {"hal": None}


def karsila(route):
    u = urllib.parse.urlparse(route.request.url)
    uc = u.path.split("/__cu__/veri/")[1]
    q = dict(urllib.parse.parse_qsl(u.query, keep_blank_values=True))
    if uc == "tebligatlar":
        SORGULAR.append(q)
        rs = [] if q.get("q") == "yok" else [r for r in SATIRLAR if not q.get("grup") or r["grup"] in q["grup"].split("\n")]
        sec = {k: [] for k in SUZGEC_ANAHTARLARI}
        sec["grup"] = [{"deger": g, "etiket": g, "adet": n} for g, n in GRUPLAR]
        veri = {"toplam": len(rs), "dosya_sayisi": len({r["dosya"] for r in rs}), "sayfa": 1, "boyut": 100, "satirlar": rs, "secenekler": sec, "secenek_siniri": 300}
    elif uc == "tebligat_dosya_kimlikleri":
        veri = [] if q.get("q") == "yok" else [1, 2, 3]
    elif uc == "tebligat_istek":
        govde = json.loads(route.request.post_data or "{}")
        n = len(govde.get("dosyalar") or [])
        TAHMINLER.append(n)
        veri = {"dosya": n, "atlanan": 0, "kapali": 0, "bulma": n, "liste_ile": False, "istek": n * 2, "sure_sn": n * 6, "ptt": 2 if n == 3 else 0, "ptt_sure_sn": 20 if n == 3 else 0}
    elif uc == "tur_eslestirme":
        veri = {"gruplar": [{"anahtar": "a1", "ornek": "Vekillikten Çekilme Dilekçesi", "adet": 4, "cesit": 2, "kaynak": "zarf", "ornek_dosya": "İzmir 3. İcra 2026/4411",
                             "yazilislar": [{"yazilis": "Vekillikten Çekilme Dilekçesi", "adet": 3}, {"yazilis": "Vekillikten cekilme dilekcesi", "adet": 1}]}],
                "turler": ["Ödeme Emri", "103 Davetiyesi"]}
    elif uc == "dosyalar":
        veri = {"toplam": 0, "sayfa": 1, "boyut": 100, "satirlar": [], "secenekler": {}, "secenek_siniri": 300, "avukat_bilinmiyor": False, "genel_toplam": 0}
    elif uc == "kesinlestirme":
        veri = {"toplam": 0, "sayfa": 1, "boyut": 100, "satirlar": [], "secenekler": {"grup": []}, "secenek_siniri": 300, "genel_toplam": 0,
                "rol_bilinmiyor": 0, "avukat_bilinmiyor": False, "gruplar": [], "bugun": "2026-11-29"}
    elif uc == "listeler":
        veri = []
    elif uc == "ozet":
        veri = {"borclu": 0, "acik_icra_dosya": 3, "icra_dosya": 3, "asamalar": [], "birimler": []}
    else:
        veri = None
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"ok": True, "veri": veri}))


def gt_karsila(route):
    """Toplu işlem: başlatılınca bir yoklama boyunca "sürüyor", sonra "bitti"."""
    if route.request.method == "POST":
        POSTLAR.append(json.loads(route.request.post_data or "{}"))
        TARAMA["hal"] = {"id": 1, "durum": "suruyor", "mod": POSTLAR[-1]["mod"], "asama": "tebligat", "i": 1, "toplam": 4, "alinan": 0, "yeni_dosya": 0,
                         "teb_yazilan": 0, "teb_yeni": 0, "teb_degisen": 0, "kapsam": ("Süzgeçteki " if POSTLAR[-1].get("suzgecten") else "Seçili ") + "%d dosya" % len(POSTLAR[-1]["dosyalar"])}
        t = TARAMA["hal"]
    else:
        t = TARAMA["hal"]
        if t and t["durum"] == "suruyor":
            t = dict(t)
            TARAMA["hal"] = dict(t, durum="bitti", mesaj="Tamamlandı.")
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"tarama": t}))


KARSITLIK = """(secici) => {
  const tuval = document.createElement('canvas'); tuval.width = tuval.height = 1;
  const c = tuval.getContext('2d', { willReadFrequently: true });
  const coz = (renk) => { c.clearRect(0, 0, 1, 1); c.fillStyle = '#000'; c.fillStyle = renk; c.fillRect(0, 0, 1, 1); const d = c.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
  const lum = (r) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }; return 0.2126 * f(r[0]) + 0.7152 * f(r[1]) + 0.0722 * f(r[2]); };
  const zemin = (el) => { for (let x = el; x; x = x.parentElement) { const z = coz(getComputedStyle(x).backgroundColor); if (z[3] > 0.99) return z; } return [255, 255, 255, 1]; };
  return Array.from(document.querySelectorAll(secici)).filter((el) => el.offsetParent !== null).map((el) => {
    const y = coz(getComputedStyle(el).color), z = zemin(el);
    const a = lum(y), b = lum(z);
    return { metin: el.textContent.trim().slice(0, 18), oran: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) };
  });
}"""
TEMALAR = ["armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "uyap", "koyu"]
SAYFA = """<!doctype html><html lang=tr data-cu-tema=armonia><head><meta charset=utf-8></head>
<body style="margin:0"><div id=av-sidebar-wrapper style="position:fixed;left:0;top:60px;width:220px;bottom:0"><div class=sidebar-top-part></div></div>
<div id=page-content-wrapper style="margin-left:220px;height:100vh"></div></body></html>"""

with sync_playwright() as p:
    b = p.chromium.launch()
    s = b.new_page(viewport={"width": 1500, "height": 900}, locale="tr-TR")
    hatalar = []
    s.on("pageerror", lambda x: hatalar.append(str(x)))
    s.route("**/__cu__/veri/**", karsila)
    s.route("**/__uyap_agent__/icra_guncelle**", gt_karsila)
    s.route("http://sahte.test/", lambda r: r.fulfill(status=200, content_type="text/html", body=SAYFA))
    s.goto("http://sahte.test/")
    s.add_style_tag(path=TEMA)
    s.add_script_tag(path=JS)
    s.evaluate("window.__cuIcraTakipAc()")
    s.wait_for_selector("#cu-icra .i-sekmeler button")
    en_dusuk = {}

    def karsitlik(secici):
        """Seçicinin görünen öğeleri: bütün temalarda en düşük karşıtlık (eşik 4.5)."""
        for tema in TEMALAR:
            s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
            s.wait_for_timeout(40)
            olcum = s.evaluate(KARSITLIK, secici)
            assert olcum, "karşıtlık: görünen öğe yok: " + secici
            for o in olcum:
                if o["oran"] < en_dusuk.get(secici, (99, ""))[0]:
                    en_dusuk[secici] = (round(o["oran"], 2), tema + ": " + o["metin"])
        s.evaluate("document.documentElement.setAttribute('data-cu-tema', 'armonia')")

    # ── Dosya Listesi (boş büro): yol gösteren boş durum + iş grubu etiketi ──
    s.wait_for_selector("#cu-icra .i-arac .i-is-etiket")
    assert "Büroda henüz kayıtlı dosya yok" in s.inner_text("#cu-icra table.dl") and "Yeni ve kapanan dosyalar" in s.inner_text("#cu-icra table.dl")
    assert s.inner_text("#cu-icra .i-liste-cubuk b") == "Listelerim"
    assert s.eval_on_selector("#cu-icra .i-liste-cubuk select", "x => x.options[0].text") == "Seçilmedi (bütün dosyalar)"
    karsitlik("#cu-icra .i-is-etiket")
    karsitlik("#cu-icra .i-is-grubu .i-d:not(.ana)")
    karsitlik("#cu-icra .i-dl-sayi")
    karsitlik("#cu-icra .i-dl-ipucu span")
    # 1.12.2026: adım numaraları, "Diğer ▾", "(?) Bu ekran hakkında" ve açık açıklama kutusu.
    karsitlik("#cu-icra .i-sekmeler button")
    karsitlik("#cu-icra .i-sekmeler .no")
    karsitlik("#cu-icra .i-ipucu-ac")
    s.click("#cu-icra .i-ipucu-ac")
    karsitlik("#cu-icra .i-ipucu-metin span")
    s.click("#cu-icra .i-ipucu-ac")
    s.click("#cu-icra .i-sekmeler .i-diger")
    karsitlik("#cu-icra .i-sekme-menu button")
    s.keyboard.press("Escape")
    s.click("#cu-icra .i-sekmeler button:has-text('Kesinleştirme')")
    karsitlik("#cu-icra .i-sekmeler button.on .no")
    # 1.12.2026: tablo araç çubuğu ve seçim çubuğu.
    karsitlik("#cu-icra .i-sutun-dugme")
    karsitlik("#cu-icra .i-secim .alt")
    s.wait_for_selector("#cu-icra .i-arac .i-is-grubu + .i-is-grubu")
    karsitlik("#cu-icra .i-is-etiket")

    # ── Tebligatlar ──
    s.click("#cu-icra .i-sekmeler button:has-text('Tebligatlar')")
    s.wait_for_selector("#cu-icra table.teb tbody.teb-dosya")
    dugmeler = s.eval_on_selector_all("#cu-icra .i-arac button:not(.m-ac)", "x => x.map(t => t.innerText)")
    assert dugmeler == ["Tebligatları UYAP'tan al…", "Excel'e aktar", "Tanınmayan türler…"], dugmeler
    assert s.locator("#cu-icra .i-arac button.ana").count() == 1 and "ana" in s.get_attribute("#cu-icra .i-gt-dugme", "class")
    basliklar = s.eval_on_selector_all("#cu-icra table.teb th .i-sirala", "x => x.map(t => t.innerText.trim())")
    assert basliklar[:5] == ["İcra Dairesi", "Dosya No", "Borçlu / Muhatap", "Tebligat Türü", "Tebliğ / Son Durum"] and "Tarafımız" in basliklar, basliklar
    durumlar = s.eval_on_selector_all("#cu-icra .i-arac select option", "x => x.map(t => t.text)")
    assert durumlar == ["Açık dosyalar", "Kapalı dosyalar", "Açık ve kapalı dosyalar"], durumlar
    secim = s.inner_text("#cu-icra .i-secim")
    assert "Süzgeçteki 3 dosyayı seç" in secim and "Seçimi kaldır" in secim and "Seçili dosya yok" in secim, secim
    # E-tebligat PTT'de sorgulanmaz: "henüz sorgulanmadı" denmez
    hucreler = s.eval_on_selector_all("#cu-icra table.teb tbody tr td:nth-child(6)", "x => x.map(t => t.innerText.trim())")
    assert hucreler == ["TESLİM EDİLDİ", "—", "PTT'de henüz sorgulanmadı", "PTT'de henüz sorgulanmadı"], hucreler
    s.screenshot(path=os.path.join(CIKTI, "teb1_liste.png"))

    # Plan (süzgeç kapsamı): başlamadan önce kapsam, istek sayısı, süre, PTT; "Başlat"a basmadan istek gitmez
    s.click("#cu-icra .i-gt-dugme")
    s.wait_for_selector("#cu-icra .teb-plan .teb-plan-tahmin")
    metin = s.inner_text("#cu-icra .teb-plan")
    assert "Tebligatları UYAP'tan al — süzgeçteki 3 dosya" in metin and "en az 6 istek" in metin, metin
    assert "dosya başına evrak listesi (3)" in metin and "sonucu belli olmayan 2 barkod" in metin, metin
    assert "Tebligatı hiç alınmamış dosyalar için: Dosya Listesi" in metin, "kapsamın sınırı yazıyor"
    assert TAHMINLER == [3] and not POSTLAR
    assert s.get_attribute("#cu-icra .i-gt-dugme", "aria-expanded") == "true"
    for secici in ["#cu-icra .teb-plan > div:first-child", "#cu-icra .teb-plan .i-gt-not", "#cu-icra .teb-plan label", "#cu-icra .teb-plan .i-d:not(.ana)", "#cu-icra .i-secim .alt",
                   "#cu-icra .i-sayfa > span", "#cu-icra .i-durum"]:
        karsitlik(secici)
    s.screenshot(path=os.path.join(CIKTI, "teb2_plan_suzgec.png"))
    s.click("#cu-icra .teb-plan button:has-text('Vazgeç')")
    assert s.locator("#cu-icra .teb-plan").count() == 0 and not POSTLAR

    # Seçim: düğme ve plan seçili dosyaları söyler; seçim süzgeçten bağımsız
    kutular = s.locator("#cu-icra table.teb input.i-dosya-sec")
    kutular.nth(0).check()
    kutular.nth(2).check()
    assert s.inner_text("#cu-icra .i-gt-dugme") == "Tebligatları UYAP'tan al… (2 seçili)"
    assert s.inner_text("#cu-icra .i-secim-sayi") == "2 dosya seçili"
    s.click("#cu-icra .i-gt-dugme")
    s.wait_for_selector("#cu-icra .teb-plan .teb-plan-tahmin")
    metin = s.inner_text("#cu-icra .teb-plan")
    assert "Tebligatları UYAP'tan al — seçili 2 dosya" in metin and "en az 4 istek" in metin and "Seçim süzgeçten bağımsızdır" in metin, metin
    assert "kayıtlı barkod yok" in metin and s.locator("#cu-icra .teb-plan button:has-text('Yalnız PTT')").is_disabled(), "PTT'de sorulacak barkod yoksa düğme kapalı"
    assert TAHMINLER[-1] == 2
    # Plan açıkken seçim değişirse eski kapsamla başlatılmasın: kutu kapanır
    kutular.nth(3).check()
    assert s.locator("#cu-icra .teb-plan").count() == 0 and s.inner_text("#cu-icra .i-gt-dugme").endswith("(3 seçili)")
    kutular.nth(3).uncheck()
    s.click("#cu-icra .i-gt-dugme")
    s.wait_for_selector("#cu-icra .teb-plan .teb-plan-tahmin")
    s.screenshot(path=os.path.join(CIKTI, "teb3_plan_secim.png"))
    s.click("#cu-icra .teb-plan button:has-text('Başlat (2 dosya)')")
    s.wait_for_selector("#cu-icra .i-gt[aria-label='Toplu işlem']")
    assert POSTLAR == [{"mod": "tebligat", "dosyalar": [1, 2], "suzgecten": False, "ptt": True}], POSTLAR
    assert s.locator("#cu-icra .teb-plan").count() == 0
    # Sürerken: işin kendi adı ("güncelleniyor" değil), düğmede "İşlem sürüyor · %25"
    ilerleme = s.inner_text("#cu-icra .i-gt[aria-label='Toplu işlem']")
    assert "Toplu işlem" in ilerleme and "Tebligatlar UYAP'tan alınıyor — Seçili 2 dosya" in ilerleme and "güncelleniyor" not in ilerleme, ilerleme
    assert s.inner_text("#cu-icra .i-gt-dugme") == "İşlem sürüyor · %25"
    s.screenshot(path=os.path.join(CIKTI, "teb4_suruyor.png"))
    s.wait_for_function("() => /Son işlem: Tebligatlar — tamamlandı/.test((document.querySelector('#cu-icra .i-gt') || {}).innerText || '')", timeout=15000)
    assert s.inner_text("#cu-icra .i-gt-dugme").startswith("Tebligatları UYAP'tan al…")
    s.click("#cu-icra .i-gt button:has-text('Kapat')")
    # Seçimi kaldır
    s.click("#cu-icra .i-secim-birak")
    assert s.inner_text("#cu-icra .i-secim-sayi") == "Seçili dosya yok" and s.inner_text("#cu-icra .i-gt-dugme") == "Tebligatları UYAP'tan al…"

    # Kimlikler istenirken kapsam değişirse (yanıt gelmeden satır seçildi) kutu eski kapsamla açılmaz
    s.evaluate("""() => { const f = window.fetch; window.__asilFetch = f;
        window.fetch = (u, o) => String(u).includes('tebligat_dosya_kimlikleri') ? new Promise(r => setTimeout(() => r(f(u, o)), 500)) : f(u, o); }""")
    onceki_tahmin = len(TAHMINLER)
    s.click("#cu-icra .i-gt-dugme")
    kutular.nth(0).check()
    s.wait_for_timeout(1100)
    assert s.locator("#cu-icra .teb-plan").count() == 0 and len(TAHMINLER) == onceki_tahmin, "süzgeç kapsamıyla alınan kimliklerle, seçim varken kutu açılmamalı"
    assert s.inner_text("#cu-icra .i-gt-dugme").endswith("(1 seçili)")
    s.evaluate("() => { window.fetch = window.__asilFetch; }")
    s.click("#cu-icra .i-secim-birak")

    # Yalnız PTT'de sorgula (süzgeç kapsamı; UYAP'a gitmeyen iş)
    s.click("#cu-icra .i-gt-dugme")
    s.wait_for_selector("#cu-icra .teb-plan .teb-plan-tahmin")
    s.click("#cu-icra .teb-plan button:has-text('Yalnız PTT')")
    s.wait_for_selector("#cu-icra .i-gt[aria-label='Toplu işlem']")
    assert POSTLAR[-1] == {"mod": "ptt", "dosyalar": [1, 2, 3], "suzgecten": True}, POSTLAR[-1]
    assert "Barkodlar PTT'de sorgulanıyor — Süzgeçteki 3 dosya" in s.inner_text("#cu-icra .i-gt[aria-label='Toplu işlem']")
    s.wait_for_function("() => /Son işlem: PTT sorgusu — tamamlandı/.test((document.querySelector('#cu-icra .i-gt') || {}).innerText || '')", timeout=15000)
    s.click("#cu-icra .i-gt button:has-text('Kapat')")

    # Boş durum: süzgeç varsa "Süzgeçleri kaldır"; kapsam boşsa plan istek gitmeyeceğini söyler
    s.fill("#cu-icra .i-arac input[type=search]", "yok")
    s.wait_for_function("() => /Bu süzgece uyan tebligat yok/.test(document.querySelector('#cu-icra table.teb').innerText)")
    s.click("#cu-icra .i-gt-dugme")
    s.wait_for_selector("#cu-icra .teb-plan")
    assert "UYAP'a istek gitmeyecek" in s.inner_text("#cu-icra .teb-plan") and s.locator("#cu-icra .teb-plan button:has-text('Başlat')").count() == 0
    s.click("#cu-icra .teb-plan button:has-text('Kapat')")
    s.click("#cu-icra table.teb button:has-text('Süzgeçleri kaldır')")
    s.wait_for_selector("#cu-icra table.teb tbody.teb-dosya")
    assert SORGULAR[-1].get("q") is None and s.input_value("#cu-icra .i-arac input[type=search]") == ""

    # Tanınmayan türler penceresi: açık adlar, Esc ile kapanır
    s.click("#cu-icra .i-arac button:has-text('Tanınmayan türler…')")
    s.wait_for_selector("#cu-icra .i-ortu .i-pencere")
    pencere = s.inner_text("#cu-icra .i-ortu")
    assert "Türü tanınmayan tebligatlar" in pencere and "Seçili gruplara bu türü ver" in pencere and "Şablon" not in pencere and "eşleş" not in pencere.lower(), pencere[:300]
    s.screenshot(path=os.path.join(CIKTI, "teb5_tanimayan_turler.png"))
    s.keyboard.press("Escape")
    assert s.locator("#cu-icra .i-ortu").count() == 0
    # Kaydedilmemiş tür seçimi varken Esc pencereyi kapatmaz (seçimler kaybolmasın); "Kapat" kapatır
    s.click("#cu-icra .i-arac button:has-text('Tanınmayan türler…')")
    s.wait_for_selector("#cu-icra .i-ortu .i-pencere")
    s.click("#cu-icra .i-ortu tbody input[type=checkbox]")
    s.fill("#cu-icra .i-ortu input[type=text]", "Ödeme Emri")
    s.keyboard.press("Escape")
    assert s.locator("#cu-icra .i-ortu").count() == 1, "tür kutusunda Esc pencereyi kapatmaz"
    s.click("#cu-icra .i-ortu button:has-text('Seçili gruplara bu türü ver')")
    assert "1 gruba tür verildi" in s.inner_text("#cu-icra .i-ortu")
    s.click("#cu-icra .i-ortu .i-gt-ust b")
    s.keyboard.press("Escape")
    assert s.locator("#cu-icra .i-ortu").count() == 1, "kaydedilmemiş seçim varken Esc kapatmaz"
    s.click("#cu-icra .i-ortu button:has-text('Kapat')")
    assert s.locator("#cu-icra .i-ortu").count() == 0

    # Süreçler sekmesi eski kutusunu korur (o sekmeye dokunulmadı)
    s.click("#cu-icra .i-sekmeler .i-diger")
    s.click("#cu-icra .i-sekme-menu button:has-text('Süreçler')")
    s.wait_for_selector("#cu-icra .i-gt-dugme")
    assert s.inner_text("#cu-icra .i-gt-dugme") == "Toplu tarama"

    for k, v in en_dusuk.items():
        print("  en düşük karşıtlık %-44s %5.2f  (%s)" % (k.replace("#cu-icra ", ""), v[0], v[1]))
    dusuk = {k: v for k, v in en_dusuk.items() if v[0] < 4.5}
    assert not dusuk, "karşıtlık 4.5'in altında: %s" % dusuk
    assert not hatalar, hatalar
    print("Tebligatlar sekmesi tarayıcı denemesi geçti: %d liste isteği, %d tahmin, %d başlatma" % (len(SORGULAR), len(TAHMINLER), len(POSTLAR)))
    b.close()
