# İcra → Dosya Listesi: uç veri sınaması (break-ui, 01.12.2026).
# Sahte uçlara gerçekçi en kötü veriyi verir (bileşene dokunmaz); 1366×768 ve telefon genişliğinde ekran görüntüsü
# alır, taşan / sıkışan öğeleri ölçer. UYAP'a ve canlı veritabanına istek yok.
# Çalıştırma: python araclar/icra_uc_veri_test.py uyap_core/enjekte/icra.js <çıktı klasörü> uyap_core/enjekte/tema.css
import json, sys, os, urllib.parse
from playwright.sync_api import sync_playwright

JS, CIKTI = sys.argv[1], sys.argv[2]
TEMA = sys.argv[3] if len(sys.argv) > 3 else None
os.makedirs(CIKTI, exist_ok=True)

UZUN_DAIRE = ["İstanbul Anadolu 21. İcra Dairesi", "İstanbul Banka Alacakları İcra Dairesi",
              "Ankara Abonelik Sözleşmelerinden Kaynaklanan Alacaklar İcra Dairesi", "Ağrı Doğubayazıt İcra Dairesi"]
UZUN_FIRMA = "MEHMETOĞLU İNŞAAT TAAHHÜT TURİZM GIDA TEKSTİL SANAYİ VE DIŞ TİCARET LİMİTED ŞİRKETİ"
BANKA = "TÜRKİYE GARANTİ BANKASI ANONİM ŞİRKETİ"

def satir(i, kip):
    """kip 'demo': sıradan veri; 'uc': her satırda başka bir uç durum."""
    t = {"dosya": i, "birim": "İstanbul 2. İcra Dairesi", "dosya_no": "2026/%d" % (100 + i), "dosya_tur": "İcra Dosyası", "yil": 2026,
         "dosya_turu": "İcra Dosyası", "mts_kaynakli": False, "durum": "Açık", "acik": True,
         "acilis_tarihi": "2026-03-10", "kapanis_tarihi": None, "kapanis_sebebi": "",
         "alacaklilar": ["X BANKASI A.Ş."], "borclular": ["AHMET YILMAZ"], "rol": "alacakli", "rol_etiket": "Alacaklı vekili",
         "rol_taraflar": ["X BANKASI A.Ş."], "takip_turu": "İlamsız", "takip_yolu": "Genel Haciz Yoluyla", "takip_sekli": "Örnek 7"}
    if kip != "uc":
        return t
    j = i % 8
    if j == 1:   # en uzun daire + çok uzun firma borçlu
        t.update(birim=UZUN_DAIRE[2], borclular=[UZUN_FIRMA], alacaklilar=[BANKA])
    elif j == 2:  # devredilmiş dosya numarası, altı alacaklı, on iki borçlu
        t.update(dosya_no="2026/123456 - ( 2019/98765 )", alacaklilar=[BANKA] + ["%s %d A.Ş." % ("ALACAKLI", k) for k in range(5)],
                 borclular=["BORÇLU KİŞİ %d" % k for k in range(12)], birim=UZUN_DAIRE[1])
    elif j == 3:  # eksik alanlar
        t.update(alacaklilar=[], borclular=[], rol="", rol_etiket="", rol_taraflar=[], acilis_tarihi=None, dosya_turu="",
                 takip_turu="", takip_yolu="", takip_sekli="")
    elif j == 4:  # uzun rol, uzun vekil olunan taraf, MTS
        t.update(rol="diger_alacakli", rol_etiket="Diğer haciz/rehin alacaklısı vekili", rol_taraflar=[UZUN_FIRMA, BANKA],
                 dosya_turu="İcra Dosyası (MTS'den)", mts_kaynakli=True, birim=UZUN_DAIRE[0])
    elif j == 5:  # kısa adlar
        t.update(borclular=["AY"], alacaklilar=["Ö A.Ş."], birim=UZUN_DAIRE[3])
    elif j == 6:  # boşluksuz uzun ad (yabancı unvan / e-posta biçimi)
        t.update(borclular=["VERYLONGINTERNATIONALHOLDINGCOMPANYGMBH&COKG"], alacaklilar=["info@cok-uzun-alan-adi-ornek-hukuk-burosu.example.com"])
    elif j == 7:  # kapalı dosya, uzun kapanış metni
        t.update(acik=False, durum="Kapalı (Haricen Tahsil - Alacaklının Talebiyle Takipten Vazgeçme - 12.03.2026)",
                 kapanis_tarihi="2026-03-12", kapanis_sebebi="Takipten Vazgeçme")
    return t

KIP = {"ad": "uc", "adet": 8}

def karsila(route):
    u = urllib.parse.urlparse(route.request.url)
    uc = u.path.split("/__cu__/veri/")[1]
    if uc == "dosyalar":
        satirlar = [satir(i, KIP["ad"]) for i in range(1, KIP["adet"] + 1)]
        veri = {"toplam": len(satirlar), "sayfa": 1, "boyut": 100 if len(satirlar) > 100 else 100, "satirlar": satirlar[:100],
                "secenek_siniri": 300, "avukat_bilinmiyor": False, "genel_toplam": 5312 if KIP["adet"] else 0,
                "secenekler": {k: [] for k in ["birim", "rol", "alacakli", "borclu", "dosya_no", "takip_turu", "takip_yolu", "takip_sekli",
                                                  "dosya_tur", "yil", "acilis_yil", "acilis_ay", "kapanis_yil", "kapanis_ay"]}}
        if len(satirlar) > 100:
            veri["toplam"] = len(satirlar)
    elif uc == "ozet":
        veri = {"borclu": 0, "acik_icra_dosya": 0, "icra_dosya": KIP["adet"], "asamalar": [], "birimler": []}
    elif uc == "gecmis":
        veri = []
    else:
        veri = None
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"ok": True, "veri": veri}))

def gt_karsila(route):
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"tarama": None}))

SAYFA = """<!doctype html><html lang=tr data-cu-tema=armonia><head><meta charset=utf-8>
<meta name=viewport content="width=device-width,initial-scale=1"></head>
<body style="margin:0"><div id=av-sidebar-wrapper style="position:fixed;left:0;top:60px;width:220px;bottom:0"><div class=sidebar-top-part></div></div>
<div id=page-content-wrapper style="margin-left:220px;height:100vh"></div></body></html>"""

# Taşma ölçümü: kendi kutusundan taşan ve kesilmiş (ipucusuz) metinler
OLCUM = """() => {
  const k = document.querySelector('#cu-icra'); if (!k) return {yok: true};
  const sonuc = {tasan: [], ipucusuz_kesik: 0, satir_yuk: [], yatay_kaydirma: 0};
  const tablo = k.querySelector('table.dl');
  const kutu = tablo && tablo.closest('.i-dl-kutu, .i-tablo-kutu') || (tablo && tablo.parentElement);
  if (kutu) sonuc.yatay_kaydirma = kutu.scrollWidth - kutu.clientWidth;
  k.querySelectorAll('table.dl tbody td').forEach(td => {
    const s = getComputedStyle(td);
    td.querySelectorAll('*').forEach(c => {
      const cs = getComputedStyle(c);
      if (cs.textOverflow === 'ellipsis' && c.scrollWidth > c.clientWidth + 1 && !c.title && !c.closest('[title]')) sonuc.ipucusuz_kesik++;
    });
    if (td.scrollWidth > td.clientWidth + 2 && s.overflow !== 'visible') sonuc.tasan.push(td.className + ': ' + td.innerText.slice(0, 40));
  });
  k.querySelectorAll('table.dl tbody tr').forEach((tr, i) => { if (i < 8) sonuc.satir_yuk.push(Math.round(tr.getBoundingClientRect().height)); });
  // araç çubuğu düğmeleri ekrandan taşıyor mu
  sonuc.ekran_disi_dugme = [...k.querySelectorAll('button')].filter(b => { const r = b.getBoundingClientRect(); return r.width && (r.right > innerWidth + 1); }).map(b => b.innerText.trim().slice(0, 30)).slice(0, 8);
  sonuc.metin = (k.querySelector('.i-durum, .dl-ozet, .i-sayac') || {}).innerText || '';
  return sonuc;
}"""

with sync_playwright() as p:
    b = p.chromium.launch()
    rapor = {}
    for gorunum, vp, dar in [("masaustu", {"width": 1366, "height": 768}, False), ("telefon", {"width": 390, "height": 844}, True)]:
        for kip, adet in [("demo", 8), ("uc", 8), ("uc", 0), ("uc", 1), ("demo", 1284)]:
            KIP.update(ad=kip, adet=adet)
            ad = "%s_%s_%d" % (gorunum, kip, adet)
            s = b.new_page(viewport=vp, locale="tr-TR", is_mobile=dar, has_touch=dar)
            hatalar = []
            s.on("pageerror", lambda x: hatalar.append(str(x)))
            s.route("**/__cu__/veri/**", karsila)
            s.route("**/__uyap_agent__/icra_guncelle**", gt_karsila)
            s.route("http://sahte.test/", lambda r: r.fulfill(status=200, content_type="text/html", body=SAYFA))
            s.goto("http://sahte.test/")
            if dar:
                s.evaluate("document.documentElement.classList.add('cu-dar','cu-mobil'); window.__cuDar = () => true;")
                s.evaluate("document.getElementById('page-content-wrapper').style.marginLeft='0'; document.getElementById('av-sidebar-wrapper').style.display='none'")
            if TEMA:
                s.add_style_tag(path=TEMA)
            s.add_script_tag(path=JS)
            s.evaluate("window.__cuIcraTakipAc()")
            try:
                s.wait_for_selector("#cu-icra table.dl tbody tr, #cu-icra .i-bos, #cu-icra .bos", timeout=6000)
            except Exception:
                pass
            s.wait_for_timeout(400)
            s.screenshot(path=os.path.join(CIKTI, ad + ".png"))
            rapor[ad] = dict(s.evaluate(OLCUM), hatalar=hatalar, bos_metin=s.inner_text("#cu-icra")[:0] if adet else
                             " | ".join(t.strip() for t in s.inner_text("#cu-icra").split("\n") if "dosya" in t.lower() or "kayıt" in t.lower())[:200])
            s.close()
    b.close()
    with open(os.path.join(CIKTI, "rapor.json"), "w", encoding="utf-8") as f:
        json.dump(rapor, f, ensure_ascii=False, indent=1)
    for k, v in rapor.items():
        print(k, json.dumps(v, ensure_ascii=False)[:600])
