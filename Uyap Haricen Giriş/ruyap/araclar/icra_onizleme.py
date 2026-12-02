# İcra Takip Süreçleri sayfasını GERÇEK VERİYLE ama canlıya ve UYAP'a dokunmadan çizer (29.11.2026).
# Veri: büro veritabanı yedeğinin geçici kopyası → `cargo test --lib icra_api::onizleme::sunucu -- --ignored`
# (yerel veri uçlarını 127.0.0.1:8899'da yanıtlar). Bu betik başsız tarayıcıda sahte bir kabuk sayfası açar, tema.css
# ile icra.js'i yükler, `/__cu__/veri/…` isteklerini önizleme sunucusuna aktarır; UYAP'a giden uçlar (toplu tarama,
# borçlu sorgusu …) sahte yanıt alır, hiçbir istek dışarı çıkmaz.
#
#   python araclar/icra_onizleme.py <çıktı klasörü> [adım betiği.py] [--tema koyu] [--genislik 1500] [--kapi 8899] [--mobil 1]
#
# Adım betiği verilmezse bütün sekmeler sırayla açılır; her sekmenin ekran görüntüsü ve görünen düğmelerinin dökümü
# (ad + ipucu) alınır. Adım betiği `adim(s, cek, yaz)` işlevini tanımlar: s = sayfa, cek(ad) = ekran görüntüsü,
# yaz(…) = döküm dosyasına satır.
# DİKKAT: ekran görüntüleri kişisel veri içerir → çıktı klasörü DEPO DIŞINDA olmalı; görüntüler paylaşılmaz.
import json, os, sys, urllib.request, urllib.error, importlib.util
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8")
ARG = [a for a in sys.argv[1:]]


def secenek(ad, varsayilan):
    if ad in ARG:
        i = ARG.index(ad)
        deger = ARG[i + 1]
        del ARG[i:i + 2]
        return deger
    return varsayilan


TEMA_ADI = secenek("--tema", "armonia")
GENISLIK = int(secenek("--genislik", "1500"))
YUKSEKLIK = int(secenek("--yukseklik", "900"))
KAPI = int(secenek("--kapi", "8899"))
MOBIL = secenek("--mobil", "") == "1"      # telefon görünümü: dar ekran + mobil.js'in koyduğu sınıflar
if MOBIL:
    GENISLIK, YUKSEKLIK = 390, 844
CIKTI = ARG[0]
ADIM = ARG[1] if len(ARG) > 1 else None
KOK = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JS = os.path.join(KOK, "uyap_core", "enjekte", "icra.js")
TEMA = os.path.join(KOK, "uyap_core", "enjekte", "tema.css")
assert os.path.abspath(CIKTI).lower().find(os.path.abspath(os.path.join(KOK, "..", "..")).lower()) != 0, "çıktı klasörü depo dışında olmalı"
os.makedirs(CIKTI, exist_ok=True)

SAYFA = """<!doctype html><html lang=tr data-cu-tema=%s><head><meta charset=utf-8></head>
<body style="margin:0"><div id=av-sidebar-wrapper style="position:fixed;left:0;top:60px;width:220px;bottom:0"><div class=sidebar-top-part></div></div>
<div id=page-content-wrapper style="margin-left:220px;height:100vh"></div></body></html>""" % TEMA_ADI

ISTEKLER = []  # (yöntem, yol) — yalnız uç adları; gövde ve yanıt yazılmaz


def veri_aktar(route):
    istek = route.request
    yol = istek.url.split("/__cu__/veri/", 1)[1]
    ISTEKLER.append((istek.method, "veri/" + yol.split("?")[0]))
    govde = istek.post_data_buffer if istek.method == "POST" else None
    r = urllib.request.Request("http://127.0.0.1:%d/__cu__/veri/%s" % (KAPI, yol), data=govde, method=istek.method,
                               headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=120) as y:
            route.fulfill(status=y.status, content_type="application/json; charset=utf-8", body=y.read())
    except urllib.error.HTTPError as h:
        route.fulfill(status=h.code, content_type="application/json; charset=utf-8", body=h.read())


def ajan_sahte(route):
    """UYAP'a istek atan uçlar: önizlemede hiçbir şey başlamaz. Toplu iş durumu "yok", başlatma isteği reddedilir."""
    istek = route.request
    yol = istek.url.split("/__uyap_agent__/", 1)[1].split("?")[0]
    ISTEKLER.append((istek.method, "ajan/" + yol))
    if yol == "icra_guncelle" and istek.method == "GET":
        return route.fulfill(status=200, content_type="application/json", body=json.dumps({"tarama": None}))
    route.fulfill(status=409, content_type="application/json",
                  body=json.dumps({"ok": False, "error": "Önizleme: UYAP'a istek atılmaz."}))


def dugme_dokumu(s, kapsam="#cu-icra"):
    """Görünen düğmeler: ad, ipucu, sınıf, pasif mi (kişisel veri yok: yalnız denetim metinleri)."""
    return s.evaluate("""(kapsam) => [...document.querySelectorAll(kapsam + ' button, ' + kapsam + ' select, ' + kapsam + ' a[href]')]
        .filter(b => b.offsetParent !== null && !b.closest('table tbody') && !b.closest('th'))
        .map(b => ({ad: (b.tagName === 'SELECT' ? '[seçim] ' + (b.options[b.selectedIndex] || {}).text : b.innerText || b.getAttribute('aria-label') || '').trim().replace(/\\s+/g, ' ').slice(0, 70),
                     ipucu: (b.title || '').slice(0, 160), sinif: b.className, pasif: !!b.disabled,
                     yer: (b.closest('[class]') && b.parentElement.className) || ''}))""", kapsam)


with sync_playwright() as p:
    b = p.chromium.launch()
    s = b.new_page(viewport={"width": GENISLIK, "height": YUKSEKLIK}, locale="tr-TR")
    hatalar = []
    s.on("pageerror", lambda x: hatalar.append(str(x)))
    s.route("**/__cu__/veri/**", veri_aktar)
    s.route("**/__uyap_agent__/**", ajan_sahte)
    s.route("http://sahte.test/", lambda r: r.fulfill(status=200, content_type="text/html", body=SAYFA))
    s.goto("http://sahte.test/")
    if MOBIL:
        s.evaluate("document.documentElement.classList.add('cu-mobil', 'cu-dar'); window.__cuDar = () => true;"
                   "document.getElementById('av-sidebar-wrapper').style.display = 'none';"
                   "document.getElementById('page-content-wrapper').style.marginLeft = '0'")
    s.add_style_tag(path=TEMA)
    s.add_script_tag(path=JS)
    s.evaluate("window.__cuIcraTakipAc()")
    s.wait_for_selector("#cu-icra .i-sekmeler button")
    s.wait_for_timeout(1500)
    dokum = open(os.path.join(CIKTI, "dokum.txt"), "w", encoding="utf-8")

    def yaz(*a):
        dokum.write(" ".join(str(x) for x in a) + "\n")

    sayac = [0]

    def cek(ad, tam=False):
        sayac[0] += 1
        yol = os.path.join(CIKTI, "%02d_%s.png" % (sayac[0], ad))
        s.screenshot(path=yol, full_page=tam)
        return yol

    if ADIM:
        spec = importlib.util.spec_from_file_location("adim_betigi", ADIM)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        m.adim(s, cek, yaz)
    else:
        sekmeler = s.eval_on_selector_all("#cu-icra .i-sekmeler button", "x => x.map(t => t.innerText.trim())")
        yaz("SEKMELER:", " | ".join(sekmeler))
        for i, ad in enumerate(sekmeler):
            s.locator("#cu-icra .i-sekmeler button").nth(i).click()
            s.wait_for_timeout(2500)
            try:
                s.wait_for_load_state("networkidle", timeout=20000)
            except Exception:
                pass
            cek("sekme_" + "".join(ch for ch in ad if ch.isalnum()))
            yaz("\n=== " + ad)
            for d in dugme_dokumu(s):
                yaz("  [%s]%s  «%s»  (%s)" % (d["ad"], " (pasif)" if d["pasif"] else "", d["ipucu"], d["sinif"]))
    yaz("\nSAYFA HATALARI:", len(hatalar))
    for h in hatalar[:10]:
        yaz("  ", h[:300])
    uclar = {}
    for y, u in ISTEKLER:
        uclar[(y, u)] = uclar.get((y, u), 0) + 1
    yaz("\nİSTEKLER (uç adı ve adet):")
    for (y, u), n in sorted(uclar.items()):
        yaz("  %s %s × %d" % (y, u, n))
    dokum.close()
    b.close()
print("bitti:", CIKTI, "| sayfa hatası:", len(hatalar))
