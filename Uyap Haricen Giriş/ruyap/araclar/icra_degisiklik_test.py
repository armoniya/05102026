# İcra Takip Süreçleri → güncelleme değişiklikleri (1.12.2026): sahte uçlarla tarayıcı denemesi.
# Toplu işlem bitince sonuç kutusunda değişiklik özeti ve "Değişiklikleri göster"; pencere (güncelleme seçimi, tür
# düğmeleri, sütun başlığı süzgeci, satıra tıklayınca dosya penceresi); sekme bandındaki "Son değişiklikler"; dokuz
# temada yazı / zemin karşıtlığı. UYAP'a hiçbir istek gitmez.
# Çalıştırma: python araclar/icra_degisiklik_test.py uyap_core/enjekte/icra.js <çıktı klasörü> uyap_core/enjekte/tema.css
import json, os, sys, urllib.parse
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8")
JS, CIKTI, TEMA = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(CIKTI, exist_ok=True)

OZET = {"olay": 4, "dosya": 3, "turler": [
    {"tur": "dosya_durumu", "etiket": "Dosya durumu (UYAP)", "adet": 2, "dosya": 2},
    {"tur": "yeni_dosya", "etiket": "Yeni dosya", "adet": 1, "dosya": 1},
    {"tur": "taraf_eklendi", "etiket": "Taraf eklendi", "adet": 1, "dosya": 1}]}


def olay(i, dosya, birim, no, tur, etiket, eski, yeni, taraf="", aciklama=""):
    return {"id": i, "dosya": dosya, "birim": birim, "dosya_no": no, "dosya_durumu": "Açık", "taraf": taraf, "tur": tur, "tur_etiket": etiket,
            "eski": eski, "yeni": yeni, "aciklama": aciklama, "zaman": "2026-12-01 09:10"}


OLAYLAR = [
    olay(1, 11, "İzmir 1. İcra Dairesi", "2024/11224", "dosya_durumu", "Dosya durumu (UYAP)", "Açık", "Kapalı (Takipsizlik)"),
    olay(2, 12, "İzmir 4. İcra Dairesi", "2023/15444", "dosya_durumu", "Dosya durumu (UYAP)", "Açık", "Kapalı (Haricen Tahsil)"),
    olay(3, 13, "Manisa 2. İcra Dairesi", "2026/77", "yeni_dosya", "Yeni dosya", "", "Açık", aciklama="İcra Dosyası"),
    olay(4, 11, "İzmir 1. İcra Dairesi", "2024/11224", "taraf_eklendi", "Taraf eklendi", "", "Borçlu", taraf="AYŞE YILDIZ"),
]
GUNCELLEMELER = [
    {"id": 7, "tur": "liste", "kapsam": "Bütün açık dosyalar", "baslangic": "2026-12-01 09:05", "bitis": "2026-12-01 09:12", "durum": "bitti",
     "mesaj": "Tamamlandı: 7013 açık dosya güncellendi (1 yeni, 2 kapandı).", "olay": 4, "dosya": 3},
    {"id": 5, "tur": "taraf", "kapsam": "Seçili 3 dosya", "baslangic": "2026-11-30 18:20", "bitis": "2026-11-30 18:25", "durum": "bitti",
     "mesaj": "Tamamlandı.", "olay": 0, "dosya": 0},
]
ISTEKLER = []
TARAMA = {"n": 0}


def karsila(route):
    u = urllib.parse.urlparse(route.request.url)
    uc = u.path.split("/__cu__/veri/")[1]
    q = dict(urllib.parse.parse_qsl(u.query, keep_blank_values=True))
    ISTEKLER.append((uc, q))
    if uc == "guncellemeler":
        turler = [t for t in q.get("tur", "").split(",") if t]
        veri = [g for g in GUNCELLEMELER if not turler or g["tur"] in turler]
    elif uc == "guncelleme":
        g = next(x for x in GUNCELLEMELER if x["id"] == int(q["id"]))
        veri = dict(g, rapor=[], ozet=OZET if g["olay"] else {"olay": 0, "dosya": 0, "turler": []}, olaylar=OLAYLAR if g["olay"] else [], kesik=False)
    elif uc == "dosyalar":
        veri = {"toplam": 0, "sayfa": 1, "boyut": 100, "satirlar": [], "secenekler": {}, "secenek_siniri": 300, "avukat_bilinmiyor": False, "genel_toplam": 0}
    elif uc == "listeler":
        veri = []
    elif uc == "ozet":
        veri = {"borclu": 0, "acik_icra_dosya": 3, "icra_dosya": 3, "asamalar": [], "birimler": []}
    else:
        veri = None
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"ok": True, "veri": veri}))


def gt_karsila(route):
    """İlk yoklamada iş sürüyor, sonra bitti (değişiklik özetiyle)."""
    TARAMA["n"] += 1
    t = {"id": "a1", "durum": "calisiyor", "mod": "liste", "asama": "liste", "i": 1, "toplam": 4, "alinan": 0, "yeni_dosya": 0, "kapsam": "Bütün açık dosyalar",
         "guncelleme_id": 7, "degisiklik": None}
    if TARAMA["n"] > 1:
        t = dict(t, durum="bitti", mesaj="Tamamlandı: 7013 açık dosya güncellendi (1 yeni, 2 kapandı).", degisiklik=OZET, rapor=[], uyarilar=[])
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
    s = b.new_page(viewport={"width": 1366, "height": 728}, locale="tr-TR")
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
        for tema in TEMALAR:
            s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
            s.wait_for_timeout(40)
            olcum = s.evaluate(KARSITLIK, secici)
            assert olcum, "karşıtlık: görünen öğe yok: " + secici
            for o in olcum:
                if o["oran"] < en_dusuk.get(secici, (99, ""))[0]:
                    en_dusuk[secici] = (round(o["oran"], 2), tema + ": " + o["metin"])
        s.evaluate("document.documentElement.setAttribute('data-cu-tema', 'armonia')")

    # 1) Süren iş biter: sonuç kutusunda özet ve düğme
    s.wait_for_selector("#cu-icra .i-degisim-ozet", timeout=15000)
    ozet = s.inner_text("#cu-icra .i-degisim-ozet")
    assert "3 dosyada 4 değişiklik" in ozet and "Dosya durumu (UYAP) 2" in ozet and "Yeni dosya 1" in ozet, ozet
    s.screenshot(path=os.path.join(CIKTI, "dg1_ozet.png"))
    karsitlik("#cu-icra .i-degisim-ozet b")
    karsitlik("#cu-icra .i-degisim-ozet span")

    # 2) Pencere: dört satır, tür düğmeleri, güncelleme seçimi
    s.click("#cu-icra .i-degisim-ozet button")
    s.wait_for_selector("#cu-icra .i-degisim table.dp-tablo tbody tr")
    assert s.locator("#cu-icra .i-degisim table.dp-tablo tbody tr").count() == 4
    turler = s.eval_on_selector_all("#cu-icra .i-degisim-turler button", "x => x.map(b => b.textContent)")
    assert turler == ["Tümü 4", "Dosya durumu (UYAP) 2", "Yeni dosya 1", "Taraf eklendi 1"], turler
    secenekler = s.eval_on_selector_all("#cu-icra .i-degisim select option", "x => x.map(o => o.textContent)")
    assert len(secenekler) == 2 and "Yeni ve kapanan dosyalar · 4 değişiklik" in secenekler[0] and "değişiklik yok" in secenekler[1], secenekler
    ilk_istek = [x for x in ISTEKLER if x[0] == "guncellemeler"][-1][1]
    assert ilk_istek["tur"] == "liste,taraf,takip,hepsi", ilk_istek
    basliklar = s.eval_on_selector_all("#cu-icra .i-degisim th button", "x => x.map(b => b.textContent)")
    assert basliklar == ["İcra Dairesi", "Dosya No", "Taraf", "Değişiklik", "Önce", "Şimdi", "Ayrıntı"], basliklar
    s.screenshot(path=os.path.join(CIKTI, "dg2_pencere.png"))
    karsitlik("#cu-icra .i-degisim td")
    karsitlik("#cu-icra .i-degisim th button")
    karsitlik("#cu-icra .i-degisim-turler button")
    karsitlik("#cu-icra .i-degisim .i-gt-not")

    # Tür düğmesi daraltır; sütun başlığı süzgeci çalışır
    s.click("#cu-icra .i-degisim-turler button:has-text('Dosya durumu')")
    assert s.locator("#cu-icra .i-degisim table.dp-tablo tbody tr").count() == 2
    assert s.get_attribute("#cu-icra .i-degisim-turler button.on", "aria-pressed") == "true"
    karsitlik("#cu-icra .i-degisim-turler button.on")
    s.click("#cu-icra .i-degisim-turler button:has-text('Tümü')")
    s.fill("#cu-icra .i-degisim th:nth-child(2) input", "11224")
    assert s.locator("#cu-icra .i-degisim table.dp-tablo tbody tr").count() == 2
    assert "2 / 4 satır" in s.inner_text("#cu-icra .i-degisim .dp-sayi")
    s.fill("#cu-icra .i-degisim th:nth-child(2) input", "")

    # Başka güncelleme seçilir: değişiklik yok
    s.select_option("#cu-icra .i-degisim select", "5")
    s.wait_for_selector("#cu-icra .i-degisim .i-bilgi")
    assert "değişiklik bulunmadı" in s.inner_text("#cu-icra .i-degisim .i-bilgi")
    s.select_option("#cu-icra .i-degisim select", "7")
    s.wait_for_selector("#cu-icra .i-degisim table.dp-tablo tbody tr")

    # Satıra tıklayınca dosya penceresi açılır (dosya isteği gider)
    s.click("#cu-icra .i-degisim table.dp-tablo tbody tr:nth-child(3)")
    s.wait_for_timeout(300)
    assert any(x[0] in ("dosya", "baglar") and (x[1].get("id") == "13" or x[1].get("dosya") == "13") for x in ISTEKLER), ISTEKLER[-5:]
    # (Sahte uç dosya ayrıntısı vermediği için pencere içeriği çizilmez; isteğin gitmesi yeter.)

    # Esc / Kapat
    s.click("#cu-icra .i-degisim .i-gt-ust button:has-text('Kapat')")
    assert s.locator("#cu-icra .i-degisim-ortu").count() == 0

    # 2b) "Dosya Listesi'nde süz": liste guncelleme=7 ile istenir (açık + kapalı), etiket görünür, ✕ ile kalkar
    s.click("#cu-icra .i-liste-cubuk button:has-text('Son değişiklikler')")
    s.wait_for_selector("#cu-icra .i-degisim table.dp-tablo tbody tr")
    s.click("#cu-icra .i-degisim-alt button")
    s.wait_for_selector("#cu-icra .i-dl-guncelleme")
    assert s.locator("#cu-icra .i-degisim-ortu").count() == 0
    dq = [x for x in ISTEKLER if x[0] == "dosyalar"][-1][1]
    assert dq.get("guncelleme") == "7" and not dq.get("durum"), dq
    et = s.inner_text("#cu-icra .i-dl-guncelleme")
    assert "Güncellemede değişenler" in et and "01.12.2026 09:05" in et and "Yeni ve kapanan dosyalar" in et, et
    s.screenshot(path=os.path.join(CIKTI, "dg3_listede.png"))
    karsitlik("#cu-icra .i-dl-guncelleme .et-ad")
    s.click("#cu-icra .i-dl-guncelleme .et-x")
    s.wait_for_timeout(300)
    assert s.locator("#cu-icra .i-dl-guncelleme").count() == 0
    assert "guncelleme" not in [x for x in ISTEKLER if x[0] == "dosyalar"][-1][1]

    # 3) Sekme bandındaki "Son değişiklikler" en son güncellemeyi açar
    s.click("#cu-icra .i-liste-cubuk button:has-text('Son değişiklikler')")
    s.wait_for_selector("#cu-icra .i-degisim table.dp-tablo tbody tr")
    assert s.eval_on_selector("#cu-icra .i-degisim select", "x => x.value") == "7"
    s.keyboard.press("Escape")
    assert s.locator("#cu-icra .i-degisim-ortu").count() == 0

    # Sorgu sekmesinde tür kümesi "sorgu"
    s.click("#cu-icra .i-sekmeler button:has-text('Sorgu')")
    s.wait_for_selector("#cu-icra .i-liste-cubuk button:has-text('Son değişiklikler')")
    s.click("#cu-icra .i-liste-cubuk button:has-text('Son değişiklikler')")
    s.wait_for_timeout(300)
    assert [x for x in ISTEKLER if x[0] == "guncellemeler"][-1][1]["tur"] == "sorgu"
    assert s.locator("#cu-icra .i-degisim-ortu").count() == 0, "sorgu güncellemesi yokken pencere açılmamalı"

    dusuk = {k: v for k, v in en_dusuk.items() if v[0] < 4.5}
    for k, v in sorted(en_dusuk.items()):
        print("  en düşük karşıtlık %-45s %5.2f  (%s)" % (k, v[0], v[1]))
    assert not dusuk, "karşıtlık 4.5'in altında: %s" % dusuk
    assert not hatalar, hatalar
    b.close()
print("Değişiklik penceresi tarayıcı denemesi geçti: %d veri isteği" % len(ISTEKLER))
