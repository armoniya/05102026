"""Çalışan programda GERÇEK UYAP dosya kartını başsız tarayıcıda açar ve açık tutar; adım betikleri aynı sayfada çalışır.

Neden: sayfa içi davranış (UYAP'ın görüntüleyicisi, evrak ağacı, eklentilerimiz) yalnız gerçek sayfada görülür. Kullanıcının
tarayıcısına gerek yoktur: istekler yerel jetonla (gw_local_token) yetkilenir. Salt okuma içindir.

UYAP maliyeti: sayfa + kart + Evrak sekmesi açılışı ≈ 16 UYAP isteği (bir kez). Adımlar sayfayı yeniden yüklemez; her
belge görüntüleme 1 istektir. Mesai dışında ve az sayıda çalıştırın.

Kullanım:
  python araclar/canli_kart.py ac   <klasör> <birimId> <dosyaNo> [dakika=30] [birimTuru2=1101]   (arka planda çalıştırın)
  python araclar/canli_kart.py adim <klasör> <adım.py> [bağımsız değişkenler…]
  python araclar/canli_kart.py dur  <klasör>
Adım dosyası `calis(page, y)` tanımlar; `y.belge_tikla(locator, ad)` gerçek fareyle tıklar, belge isteğinin yanıtını ve
görüntüleyicinin durumunu döndürür. Örnek adım: araclar/canli_kep_eki.py.

Tuzaklar (29.11.2026'da hepsine düşüldü):
  • Beklerken `time.sleep` KULLANILMAZ: eşzamanlı Playwright'ta yönlendirme işleyicisi yalnız bir Playwright çağrısı
    sürerken çalışır; sleep sırasında sayfanın bütün istekleri askıda kalır (belge "yükleniyor"da takılır).
  • cdn.uyap.gov.tr engellenmez: PDF işçisi (pdf.worker) oradan gelir; engellenirse her PDF "Failed to load PDF file" der.
  • Jeton yalnız 127.0.0.1:8800'e giden isteklere eklenir; başka adreslere gitmez.
  • Çıktılar (ekran görüntüsü, istek günlüğü) kişisel veri içerebilir: klasör depo dışında olmalı.
"""
import importlib.util, json, os, sys, time
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding='utf-8')
KOK = "http://127.0.0.1:8800"
CDP = "http://127.0.0.1:9377"

DURUM = r"""() => {
  const k = document.querySelector('.dosya-sorgula-popup');
  if (!k) return {hata: 'kart yok'};
  const alan = k.querySelector('.evrak-viewer-area') || k;
  const t = alan.innerText || '';
  const g = alan.querySelector('.documentViewerBody');
  return {
    govde: !!g,
    desteklenmiyor: t.indexOf('Desteklenmeyen belge türü') >= 0,
    bos_evrak: t.indexOf('İçeriği boş evrak') >= 0,
    pdf_sayfa: alan.querySelectorAll('.react-pdf__Page').length,
    pdf_belge: alan.querySelectorAll('.react-pdf__Document').length,
    pdf_ileti: Array.from(alan.querySelectorAll('.react-pdf__message')).map(x => x.textContent.trim().slice(0, 60)),
    yazi_uzunlugu: t.length,
  };
}"""


def jeton():
    return open(os.path.join(os.environ["LOCALAPPDATA"], "UyapIcra", "gw_local_token")).read().strip()


class Yardim:
    DURUM = DURUM

    def __init__(self, page, cikti, argv):
        self.page, self.cikti, self.argv = page, cikti, argv

    def belge_tikla(self, locator, ad="", bekle=5.0):
        try:
            with self.page.expect_response(lambda r: "view_document_brd.uyap" in r.url, timeout=45000) as yan:
                locator.click(timeout=8000)
            r = yan.value
            try:
                govde = r.body()
            except Exception:
                govde = b""
            ag = {"durum": r.status, "tur": r.headers.get("content-type"), "boyut": len(govde), "imza": govde[:4].hex()}
        except Exception as x:
            ag = {"hata": str(x).splitlines()[0][:160]}
        self.page.wait_for_timeout(int(bekle * 1000))
        durum = self.page.evaluate(DURUM)
        if ad:
            self.page.screenshot(path=os.path.join(self.cikti, ad + ".png"))
        return {"ag": ag, "ekran": durum}

    @staticmethod
    def ozet(v):
        ag, e = v.get("ag") or {}, v.get("ekran") or {}
        if ag.get("hata"):
            return "İSTEK YOK: " + ag["hata"][:70]
        if e.get("pdf_sayfa"):
            gor = "PDF çizildi (%d sayfa)" % e["pdf_sayfa"]
        elif e.get("desteklenmiyor"):
            gor = "DESTEKLENMEYEN BELGE TÜRÜ"
        elif e.get("pdf_belge"):
            gor = "PDF yüklenemedi: " + ";".join(e.get("pdf_ileti") or [])
        elif e.get("govde"):
            gor = "HTML / metin (%d harf)" % e.get("yazi_uzunlugu", 0)
        else:
            gor = "boş"
        return "%s, %d bayt → %s" % (ag.get("tur"), ag.get("boyut", 0), gor)


def ac(cikti, birim, dosya_no, dakika, bt2):
    os.makedirs(cikti, exist_ok=True)
    dur, gunluk = os.path.join(cikti, "dur"), os.path.join(cikti, "istekler.jsonl")
    for f in (dur, gunluk):
        if os.path.exists(f):
            os.remove(f)
    tok = jeton()

    def yaz(*a):
        print(*a, flush=True)

    def gunluge(kayit):
        with open(gunluk, "a", encoding="utf-8") as f:
            f.write(json.dumps(kayit, ensure_ascii=False) + chr(10))

    with sync_playwright() as p:
        ctx = p.chromium.launch_persistent_context(os.path.join(cikti, "profil"), headless=True, viewport={"width": 1600, "height": 1000},
                                                   locale="tr-TR", args=["--remote-debugging-port=" + CDP.rsplit(":", 1)[1]])

        def yonlendir(route, request):
            u = request.url
            if u.startswith(KOK + "/") or u == KOK:
                h = dict(request.headers)
                h["x-uyap-local-token"] = tok
                route.continue_(headers=h)
            elif u.startswith(("data:", "blob:", "https://cdn.uyap.gov.tr/")):
                route.continue_()
            else:
                gunluge([time.strftime("%H:%M:%S"), "ENGEL", u.split("/")[2] if "://" in u else u[:20]])
                route.abort()

        ctx.route("**/*", yonlendir)
        # Dosya aramasında yargı birimi kodu bilinsin (yoksa sayfa dokuz liste isteği atar).
        ctx.add_init_script("try{localStorage.setItem('cokluuyapBirimTuru2', JSON.stringify({%s:%s}))}catch(e){}" % (json.dumps(str(birim)), json.dumps(str(bt2))))
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.on("response", lambda r: gunluge([time.strftime("%H:%M:%S"), r.request.method, r.url[len(KOK):].split("?")[0] if r.url.startswith(KOK) else "DIS",
                                               r.status, (r.headers.get("content-type") or "")[:44]]))
        page.on("dialog", lambda d: d.dismiss())
        page.on("pageerror", lambda e: gunluge([time.strftime("%H:%M:%S"), "SAYFA_HATASI", (str(e).splitlines() or [""])[0][:220]]))
        page.goto(KOK + "/", wait_until="domcontentloaded", timeout=180000)
        try:
            page.wait_for_selector("#searchId", timeout=180000, state="attached")
        except Exception:
            yaz("UYAP ana sayfası gelmedi (oturum açık mı?):", page.title()[:80])
            ctx.close()
            return 2
        page.wait_for_timeout(3000)
        acilis = page.evaluate("""async (kart) => {
            if (!window.__uyapTazeKart || !window.__uyapKartiAcDogrudan) return 'kanca yok';
            const t = await window.__uyapTazeKart(kart);
            if (!t || !t.dosyaId) return 'bulunamadı';
            return window.__uyapKartiAcDogrudan(t) ? 'açıldı' : 'kart açılamadı';
        }""", {"birimId": str(birim), "dosyaNo": dosya_no, "dosyaDurumKod": 0, "birimTuru3": ""})
        yaz("dosya kartı:", acilis)
        if acilis != "açıldı":
            ctx.close()
            return 3
        bas, sekme = time.time(), None
        while time.time() - bas < 30 and not sekme:
            sekme = page.evaluate(r"""() => {
                const k = document.querySelector('.dosya-sorgula-popup');
                if (!k) return null;
                const ad = t => t.textContent.trim().replace(/^(.+)\1$/, '$1');
                const t = Array.from(k.querySelectorAll('[role=tab]')).find(x => ad(x) === 'Evrak');
                if (!t) return null;
                if (t.getAttribute('aria-selected') !== 'true') { t.click(); return 'tıklandı'; }
                return 'seçili';
            }""")
            page.wait_for_timeout(500)
        yaz("Evrak sekmesi:", sekme)
        bas = time.time()
        while time.time() - bas < 45 and not page.evaluate("() => !!document.querySelector('.dosya-sorgula-popup .evrak-treeview [data-item-id]')"):
            page.wait_for_timeout(1000)
        yaz("HAZIR")
        bas = time.time()
        while time.time() - bas < dakika * 60 and not os.path.exists(dur):
            page.wait_for_timeout(300)
        yaz("kapanıyor")
        ctx.close()
    return 0


def adim(cikti, dosya, argv):
    spec = importlib.util.spec_from_file_location("adim", dosya)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    with sync_playwright() as p:
        b = p.chromium.connect_over_cdp(CDP)
        ctx = b.contexts[0]
        page = next((x for x in ctx.pages if x.url.startswith(KOK)), ctx.pages[0])
        m.calis(page, Yardim(page, cikti, argv))
    return 0


if __name__ == "__main__":
    if len(sys.argv) < 3 or sys.argv[1] not in ("ac", "adim", "dur"):
        print(__doc__)
        sys.exit(1)
    if sys.argv[1] == "ac":
        sys.exit(ac(sys.argv[2], sys.argv[3], sys.argv[4], float(sys.argv[5]) if len(sys.argv) > 5 else 30, sys.argv[6] if len(sys.argv) > 6 else "1101"))
    if sys.argv[1] == "adim":
        sys.exit(adim(sys.argv[2], sys.argv[3], sys.argv[4:]))
    open(os.path.join(sys.argv[2], "dur"), "w").close()
