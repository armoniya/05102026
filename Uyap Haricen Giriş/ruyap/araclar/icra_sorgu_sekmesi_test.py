# İcra Takip Süreçleri → Sorgu sekmesi: sahte uçlarla tarayıcı denemesi (28.11.2026).
# Sekmenin çizimi, durum kartları, daire kümesi düğmeleri, sütun süzgeçleri, sıralama ve satırdan dosya kartı;
# toplu sorgu sırası (seçim, "Sorgula…" tahmini, sıraya alma ve başlatma, "Sıra" kutusu, sırayı boşaltma);
# alt sekmeler (tür başına kayıt listesi: dosya grupları, kartlar, türe özgü sütun süzgeci, "<Tür> sorgula…");
# ardından yeni öğelerin (sorgu hücreleri, durum hapı, küme düğmesi, kutular) bütün temalarda yazı / zemin karşıtlığı.
# Çalıştırma: python araclar/icra_sorgu_sekmesi_test.py uyap_core/enjekte/icra.js <çıktı klasörü> uyap_core/enjekte/tema.css
import json, os, sys, urllib.parse
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8")
JS, CIKTI, TEMA = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(CIKTI, exist_ok=True)

TURLER = [("banka", "Banka"), ("arac", "Araç"), ("tapu", "Tapu"), ("sgk", "SGK"), ("sgk_haciz", "SGK Haciz"),
          ("posta_ceki", "Posta Çeki"), ("firma", "Firma"), ("icra_dosyasi", "İcra Dosyası")]
GRUPLAR = [("sorgulanmadi", "Sorgulanmadı"), ("eksik", "Eksik sorgu"), ("sirada", "Sırada"), ("var", "Varlık bulundu"), ("yok", "Varlık bulunamadı"),
           ("eski", "Sorgu eskidi"), ("engel", "Sorgulanamadı"),
           # 29.11.2026: belirsiz = iş kesinleşmeyi UYAP'ta denetler; öteki üçüne istek atılmaz (görünür, sorgulanmaz)
           ("belirsiz", "Kesinleşmesi belirsiz"), ("kesinlesmemis", "Kesinleşmemiş"), ("durmus", "İtirazlı / durdurulmuş"),
           ("pasif", "Pasif / beklemede")]
PLAN_SIRA = {"yalniz": False}   # True: yeni sorgu yok, kapsamın 3 kalemi sırada (02.12.2026 hatası)
PLAN_KES = {"kip": False}   # True: planda istek atılmayan borçlular ve kesinleşmesi belirsiz bir borçlu var
ONCELIK = ["sgk", "arac", "tapu", "banka", "sgk_haciz", "posta_ceki", "firma", "icra_dosyasi"]
KUMELER = [("genel", "Genel"), ("abonelik", "Abonelik"), ("banka", "Banka")]


def h(durum, ozet="", gun=3, eski=False, hata=""):
    return {"durum": durum, "ozet": ozet, "zaman": "25.11.2026 10:00", "gun": gun, "eski": eski, "hata": hata}


def hepsi(durum, gun=3, **ozel):
    s = {k: h(durum, gun=gun) for k, _ in TURLER}
    s.update(ozel)
    return s


def satir(bag, dosya, birim, no, borclu, kume, grup, sorgu, kurum=False, uyap=True, hak=None, son=3):
    for k, _ in TURLER:
        sorgu.setdefault(k, {"durum": "sorgulanmadi"})
    if kurum:
        sorgu["firma"] = {"durum": "yapilmaz"}
    return {"bag": bag, "dosya": dosya, "birim": birim, "dosya_no": no, "acilis_tarihi": "2025-03-10", "alacaklilar": ["ÖRNEK BANKASI A.Ş."],
            "borclu": borclu, "kurum": kurum, "kume": kume, "uyap_kesinlesti": uyap, "sorgu": sorgu, "son_gun": son, "hak": hak,
            "grup": grup, "grup_etiket": dict(GRUPLAR)[grup]}


SATIRLAR = [
    satir(101, 1, "İzmir 3. İcra Dairesi", "2025/4411", "AYŞE YILDIZ", "genel", "var",
          {"banka": h("var", "5"), "arac": h("var", "2"), "tapu": h("var", "3 taşınmaz"), "sgk": h("var", "4/A çalışan"), "sgk_haciz": h("var", "2"),
           "posta_ceki": h("yok"), "firma": h("yok"), "icra_dosyasi": h("yok")}, hak=2),
    satir(102, 2, "İzmir Abonelik Sözleşmeleri İcra Dairesi", "2026/18230", "FATMA DEMİR", "abonelik", "sorgulanmadi", {}, uyap=False, son=None),
    satir(103, 3, "Manisa 2. İcra Dairesi", "2024/2210", "KAYA İNŞAAT LTD. ŞTİ.", "genel", "eski",
          hepsi("yok", gun=5, icra_dosyasi=h("yok", gun=45, eski=True)), kurum=True, son=5),
    satir(104, 4, "İzmir Banka Alacakları İcra Dairesi", "2023/9902", "ZEYNEP ARSLAN", "banka", "eksik", {"banka": h("yok", gun=1)}, son=1),
    satir(105, 5, "İzmir Abonelik Sözleşmeleri İcra Dairesi", "2026/21544", "SELİN ÖZTÜRK", "abonelik", "engel",
          {"arac": h("engel", gun=1, hata="takip kesinleşmemiş")}, son=1),
    satir(106, 6, "İzmir 7. İcra Dairesi", "2023/9950", "OSMAN ŞAHİN", "genel", "yok", hepsi("yok", gun=12), son=12),
    # Sırada bekleyen sorguları olan borçlu: posta çeki hiç sorgulanmamış (hak bitti), araç yeniden sorulacak.
    satir(107, 7, "İzmir 12. İcra Dairesi", "2026/3105", "MURAT AYDIN", "genel", "sirada",
          {"banka": h("var", "1", gun=0), "arac": dict(h("yok", gun=40, eski=True), sirada=True, sira_neden=""),
           "posta_ceki": {"durum": "sorgulanmadi", "sirada": True, "sira_neden": "hak bitti (28.11.2026)"}}, hak=0, son=0),
]
SORGULAR, DOSYA_ISTEKLERI = [], []
# Toplu sorgu sırası: gelen plan / sıraya alma istekleri, tarama başlatma istekleri, sıranın hâli.
PLANLAR, SIRALAMALAR, TARAMALAR, BOSALTMALAR = [], [], [], []
SIRA = {"bekleyen": 2}
TARAMA = {"hal": None, "yoklama": 0}


# ── Alt sekme (Araç): kayıt başına satır ──
ARAC_SUTUN = [{"k": "plaka", "ad": "Plaka", "kodlu": False, "sayi": False, "tarih": False, "genis": False},
              {"k": "arac", "ad": "Araç", "kodlu": False, "sayi": False, "tarih": False, "genis": False},
              {"k": "model", "ad": "Yıl", "kodlu": True, "sayi": False, "tarih": False, "genis": False},
              {"k": "haciz", "ad": "Üzerindeki Hacizler", "kodlu": True, "sayi": False, "tarih": False, "genis": True},
              {"k": "yakalama", "ad": "Yakalama", "kodlu": True, "sayi": False, "tarih": False, "genis": False},
              {"k": "hsira", "ad": "Haciz Konursa Sıra", "kodlu": False, "sayi": True, "tarih": False, "genis": False}]
TUR_GRUPLAR = [("var", "Kayıt var"), ("yok", "Kayıt yok"), ("sorgulanmadi", "Sorgulanmadı"), ("engel", "Sorgulanamadı")]


def tsatir(bag, dosya, birim, no, borclu, grup, alan, gun=3, eski=False, sirada=False, hata="", haciz=""):
    return {"bag": bag, "dosya": dosya, "birim": birim, "dosya_no": no, "alacaklilar": ["ÖRNEK BANKASI A.Ş."], "borclu": borclu, "kume": "genel",
            "grup": grup, "grup_etiket": dict(TUR_GRUPLAR)[grup], "gun": gun, "zaman": "25.11.2026 10:00" if gun is not None else "", "eski": eski,
            "hata": hata, "sirada": sirada, "sira_neden": "hak bitti (28.11.2026)" if sirada else None, "_haciz": haciz,
            "alan": [{"m": m, "ek": "Haczimiz var: 2. sırada" if i == 5 and not m and haciz == "bizim" else ""} for i, m in enumerate(alan)]}


TUR_SATIRLAR = [
    tsatir(101, 1, "İzmir 3. İcra Dairesi", "2025/4411", "AYŞE YILDIZ", "var",
           ["35 TST 001", "RENAULT CLIO", "2018", "haczimiz 2. sırada (21.10.2026) · 1 rehin", "Var", ""], haciz="bizim"),
    tsatir(101, 1, "İzmir 3. İcra Dairesi", "2025/4411", "AYŞE YILDIZ", "var", ["35 TST 002", "FORD TRANSIT", "2012", "1 rehin · 1 kamu haczi", "Yok", "3."], haciz="yuklu"),
    tsatir(103, 3, "Manisa 2. İcra Dairesi", "2024/2210", "KAYA İNŞAAT LTD. ŞTİ.", "var", ["45 TST 010", "MERCEDES ACTROS", "2015", "hacizsiz", "Yok", "1."],
           gun=45, eski=True, haciz="temiz"),
    tsatir(106, 6, "İzmir 7. İcra Dairesi", "2023/9950", "OSMAN ŞAHİN", "yok", [], gun=12),
    tsatir(102, 2, "İzmir Abonelik Sözleşmeleri İcra Dairesi", "2026/18230", "FATMA DEMİR", "sorgulanmadi", [], gun=None, sirada=True),
    tsatir(105, 5, "İzmir Abonelik Sözleşmeleri İcra Dairesi", "2026/21544", "SELİN ÖZTÜRK", "engel", [], gun=1, hata="EGM ile bağlantı kurulamadı"),
]
TUR_SORGULARI = []


def tur_yaniti(q):
    TUR_SORGULARI.append(q)
    yas = lambda r: "" if r["grup"] not in ("var", "yok") else ("eski" if r["eski"] else "taze")
    uyar = lambda r, haric=None: all(haric == k or not q.get(k) or deger(r) in q[k].split("\n")
                                    for k, deger in (("grup", lambda r: r["grup"]), ("yas", yas), ("haciz", lambda r: r["_haciz"])))
    rs = [r for r in TUR_SATIRLAR if uyar(r)]
    if q.get("sirala") == "hsira":
        rs = sorted(rs, key=lambda r: (not (r["alan"] and r["alan"][5]["m"]), r["alan"][5]["m"] if r["alan"] else ""), reverse=q.get("yon") == "azalan")
    say = lambda anahtar, deger, etiket: secenek([(d, sum(1 for r in TUR_SATIRLAR if uyar(r, anahtar) and deger(r) == d))
                                                  for d in sorted({deger(r) for r in TUR_SATIRLAR if uyar(r, anahtar)})], etiket)
    sec = {"grup": say("grup", lambda r: r["grup"], dict(TUR_GRUPLAR)), "yas": say("yas", yas, {"taze": "Güncel", "eski": "Sorgu eskidi", "": "(sorgu sonucu yok)"}),
           "haciz": say("haciz", lambda r: r["_haciz"], {"bizim": "Haczimiz var", "yuklu": "Başka haciz / rehin var", "temiz": "Hacizsiz", "": "(boş)"}),
           "kume": secenek([("genel", len(rs))], dict(KUMELER)), "birim": [], "dosya_no": [], "alacakli": [], "borclu": [], "plaka": [], "arac": [],
           "model": [], "yakalama": [], "hsira": secenek([("1.", 1), ("3.", 1)]), "yil": [], "acilis_yil": [], "acilis_ay": []}
    return {"tur": "arac", "tur_adi": "Araç", "toplam": len(rs), "dosya_sayisi": len({r["dosya"] for r in rs}), "borclu_sayisi": len({r["bag"] for r in rs}),
            "sayfa": 1, "boyut": 100, "satirlar": [{k: v for k, v in r.items() if k != "_haciz"} for r in rs], "secenekler": sec, "secenek_siniri": 300,
            "genel_toplam": len(TUR_SATIRLAR), "sutunlar": ARAC_SUTUN, "gruplar": [{"kod": k, "etiket": e} for k, e in TUR_GRUPLAR],
            "kumeler": [{"kod": k, "etiket": e} for k, e in KUMELER], "sekmeler": [{"kod": k, "ad": a, "var": 2 if k == "arac" else 1} for k, a in TURLER],
            "tazelik_gun": 30, "sira_bekleyen": SIRA["bekleyen"], "bugun": "2026-11-28"}


def plan_yaniti(g):
    """Sahte tahmin: seçim varsa o kadar, yoksa 7 borçlu; tür başına borçlu kadar sorgu (firma bir eksik)."""
    borclu = len(g.get("secim") or []) or len(SATIRLAR)
    if g.get("alt"):
        g = dict(g, turler=[g["alt"]])
        borclu = 4
    turler = [t for t in ONCELIK if t in g["turler"]]
    adet = {t: borclu - (1 if t == "firma" else 0) for t in turler}
    sorgu = sum(adet.values())
    harcayan = sum(n for t, n in adet.items() if t != "sgk")
    bugun = min(sorgu, adet.get("sgk", 0) + min(harcayan, borclu * 5))
    t = {"satir": borclu, "borclu": borclu, "dosya": borclu, "sorgu": sorgu, "bugun": bugun, "sonra": sorgu - bugun, "gun": 2 if sorgu > bugun else 1,
            "taze": 3 if g.get("eksik", True) else 1, "sirada": 2, "il_gerekli": 1 if "icra_dosyasi" in turler else 0,
            "sira_bekleyen": SIRA["bekleyen"], "sira_bugun": 1, "istek": 2 * borclu + 2 * bugun + 6 * adet.get("sgk", 0) + 1, "sure_sn": 6 * bugun + 60,
            "dosya_bugun": borclu, "tazelik_gun": 30, "turler": [{"kod": t, "adet": adet[t], "hak": 0 if t == "sgk" else 1} for t in turler],
            "sgk_alt": 7, "ucretsiz_hak": 5, "istek_arasi_sn": 3.0,
            # İstek atılmayanlar; kesinleşmesi belirsiz borçlu denetim açıkken (varsayılan) plana girer (denetlenecek).
            "kesinlesmemis": 2 if PLAN_KES["kip"] else 0, "durmus": 1 if PLAN_KES["kip"] else 0, "pasif": 1 if PLAN_KES["kip"] else 0,
            "denetlenebilir": 1 if PLAN_KES["kip"] and not g.get("kesinlesme_denetle", True) else 0,
            "denetlenecek": 1 if PLAN_KES["kip"] and g.get("kesinlesme_denetle", True) else 0,
            "sira_sonra": 0, "baslat_dosyalar": list(range(1, borclu + 1))}
    if PLAN_SIRA["yalniz"]:
        t.update({"sorgu": 0, "bugun": 0, "sonra": 0, "borclu": 0, "dosya": 0, "sirada": 3, "sira_bugun": 3, "sira_sonra": 1, "istek": 11,
                  "turler": [dict(x, adet=0) for x in t["turler"]], "baslat_dosyalar": [11, 12]})
    return t


def tarama_sozlugu(durum):
    t = {"id": "t1", "durum": durum, "mod": "sorgu", "asama": "sorgu" if durum == "calisiyor" else "bitti", "kapsam": "Sorgu sırası · 7 dosya",
         "mesaj": "Sıradaki sorgular: İzmir 3. İcra Dairesi 2025/4411 (2/7 dosya)", "i": 12, "toplam": 46, "kalan_sn": 306, "aralik_sn": 3.0,
         "mola_kalan_sn": None, "alinan": 7, "yeni_dosya": 0, "taraf_cekilen": 0, "kapandi": 0, "takip_okunan": 0, "takip_okunamayan": 0,
         "sorgu_yapilan": 12, "uyari_sayisi": 0, "uyarilar": [], "rapor": [], "captcha": None}
    if durum == "bitti":
        t.update({"mesaj": "Tamamlandı: 40 sorgu yapıldı; 6 sorgu hak bittiği için sırada bekliyor.", "i": 46, "sorgu_yapilan": 40, "kalan_sn": None,
                  "rapor": ["✔ Sorgu sırası: 40 sorgu yapıldı; 6 sorgu hak bittiği için sırada bekliyor.", "SGK: 7 sorgu — 3 kayıt var, 4 kayıt yok",
                            "Hak bittiği için bekleyen 6 sorgu sırada duruyor; yarın “Devam et” ile sürer (ücretli sorguya girilmedi)."]})
    return t


def tarama_karsila(route):
    r = route.request
    if r.method == "POST":
        g = json.loads(r.post_data or "{}")
        if r.url.rstrip("/").endswith("/icra_guncelle"):
            TARAMALAR.append(g)
            TARAMA["hal"], TARAMA["yoklama"] = "calisiyor", 0
        veri = {"tarama": tarama_sozlugu(TARAMA["hal"] or "bitti")}
    else:
        # İki yoklamadan sonra biter; sıra 6 bekleyene iner.
        if TARAMA["hal"] == "calisiyor":
            TARAMA["yoklama"] += 1
            if TARAMA["yoklama"] >= 2:
                TARAMA["hal"] = "bitti"
                SIRA["bekleyen"] = 6
        veri = {"tarama": tarama_sozlugu(TARAMA["hal"]) if TARAMA["hal"] else None}
    route.fulfill(status=200, content_type="application/json", body=json.dumps(veri))


def secenek(cift, etiketler=None):
    return [{"deger": d, "etiket": (etiketler or {}).get(d, d), "adet": n} for d, n in cift]


def karsila(route):
    u = urllib.parse.urlparse(route.request.url)
    uc = u.path.split("/__cu__/veri/")[1]
    q = dict(urllib.parse.parse_qsl(u.query, keep_blank_values=True))
    g = json.loads(route.request.post_data or "{}") if route.request.method == "POST" else None
    if uc == "sorgu_plani":
        PLANLAR.append(g)
        veri = plan_yaniti(g)
    elif uc == "sorgu_sirala":
        SIRALAMALAR.append(g)
        veri = dict(plan_yaniti(g), eklenen=plan_yaniti(g)["sorgu"])
        SIRA["bekleyen"] += veri["eklenen"]
    elif uc == "sorgu_sirasi":
        n = SIRA["bekleyen"]
        veri = {"bekleyen": n, "bekleyen_dosya": 3, "bugun": max(0, n - 4), "sonra": min(n, 4), "dosya_bugun": 1, "hak_bekleyen_dosya": 2, "gun": 2,
                "istek": 9, "sure_sn": 27, "istek_arasi_sn": 3.0, "turler": [{"kod": "arac", "ad": "Araç", "adet": 1}, {"kod": "posta_ceki", "ad": "Posta Çeki", "adet": max(0, n - 1)}],
                "bugun_yapilan": 40, "bugun_atlanan": 3, "bugun_hata": 1,
                "nedenler": [{"durum": "atlandi", "neden": "UYAP'ta takibi kesinleşmiş görünmüyor", "adet": 3}, {"durum": "hata", "neden": "UYAP: EGM ile bağlantı kurulamadı", "adet": 1}]}
    elif uc == "sorgu_sira_bosalt":
        BOSALTMALAR.append(g)
        veri = {"cikarilan": SIRA["bekleyen"]}
        SIRA["bekleyen"] = 0
    elif uc == "sorgu_tur_listesi":
        veri = tur_yaniti(q)
    elif uc == "sorgu_listesi":
        SORGULAR.append(q)
        rs = [s for s in SATIRLAR if (not q.get("kume") or s["kume"] in q["kume"].split("\n")) and (not q.get("grup") or s["grup"] in q["grup"].split("\n"))
              and (not q.get("banka") or s["sorgu"]["banka"]["durum"] in q["banka"].split("\n"))]
        say = lambda alan: secenek([(k, sum(1 for s in SATIRLAR if s[alan] == k)) for k in sorted({s[alan] for s in SATIRLAR})],
                                   dict(GRUPLAR) if alan == "grup" else dict(KUMELER))
        hucre_etiket = {"var": "Kayıt var", "yok": "Kayıt yok", "sorgulanmadi": "Sorgulanmadı", "engel": "Sorgulanamadı", "yapilmaz": "Yapılmaz (kurum borçlu)"}
        sec = {"grup": say("grup"), "kume": say("kume"), "birim": secenek([(b, 1) for b in sorted({s["birim"] for s in SATIRLAR})]),
               "dosya_no": [], "alacakli": [], "borclu": [], "yil": secenek([("2026", 2), ("2025", 1)]), "acilis_yil": [], "acilis_ay": []}
        for k, _ in TURLER:
            ds = sorted({s["sorgu"][k]["durum"] for s in SATIRLAR})
            sec[k] = secenek([(x, sum(1 for s in SATIRLAR if s["sorgu"][k]["durum"] == x)) for x in ds], hucre_etiket)
        veri = {"toplam": len(rs), "dosya_sayisi": len({s["dosya"] for s in rs}), "sayfa": 1, "boyut": 100, "satirlar": rs, "secenekler": sec,
                "secenek_siniri": 300, "genel_toplam": len(SATIRLAR), "gruplar": [{"kod": k, "etiket": e} for k, e in GRUPLAR],
                "kumeler": [{"kod": k, "etiket": e} for k, e in KUMELER], "turler": [{"kod": k, "ad": a, "standart": True} for k, a in TURLER],
                "tazelik_gun": 30, "rol_bilinmiyor": 0, "disi": {"kesinlesmemis": 4100, "belirsiz": 520, "durmus": 37, "pasif": 12, "ipotek_rehin": 3}, "bugun": "2026-11-28",
                "sira_bekleyen": SIRA["bekleyen"], "oncelik": ONCELIK}
    elif uc == "dosyalar":
        veri = {"toplam": 0, "sayfa": 1, "boyut": 100, "satirlar": [], "secenek_siniri": 300, "avukat_bilinmiyor": False, "genel_toplam": 0, "secenekler": {}}
    elif uc == "dosya":
        DOSYA_ISTEKLERI.append(q.get("id"))
        i = int(q.get("id", "1"))
        veri = {"kunye": {"id": i, "dosya_no": "2025/4411", "birim": "İzmir 3. İcra Dairesi", "tur": "İcra Dosyası", "acik": True, "durum": "Açık",
                          "islem_durumu_etiket": "Açık", "acilis_tarihi": "2025-03-10", "uyap": {}, "talimat": False},
                "takip": {}, "taraflar": [], "tebligatlar": [], "alinamayan": []}
    elif uc == "borclu_sorgulari":
        veri = {"dosya_islem_durumu": "aktif", "borclular": [], "turler": [], "sgk_altlari": []}
    elif uc in ("gecmis", "listeler"):
        veri = []
    elif uc == "ozet":
        veri = {"borclu": 0, "acik_icra_dosya": 0, "icra_dosya": 0, "asamalar": [], "birimler": []}
    else:
        veri = None
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"ok": True, "veri": veri}))


SAYFA = """<!doctype html><html lang=tr data-cu-tema=armonia><head><meta charset=utf-8></head>
<body style="margin:0"><div id=av-sidebar-wrapper style="position:fixed;left:0;top:60px;width:220px;bottom:0"><div class=sidebar-top-part></div></div>
<div id=page-content-wrapper style="margin-left:220px;height:100vh"></div></body></html>"""

# Yazının, ilk saydam olmayan ata zeminine karşı karşıtlığı (renkler tuvalde çözülür: color-mix de çalışır).
KARSITLIK = """(secici) => {
  const tuval = document.createElement('canvas'); tuval.width = tuval.height = 1;
  const c = tuval.getContext('2d', { willReadFrequently: true });
  const coz = (renk) => { c.clearRect(0, 0, 1, 1); c.fillStyle = '#000'; c.fillStyle = renk; c.fillRect(0, 0, 1, 1); const d = c.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
  const lum = (r) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }; return 0.2126 * f(r[0]) + 0.7152 * f(r[1]) + 0.0722 * f(r[2]); };
  const zemin = (el) => { for (let x = el; x; x = x.parentElement) { const z = coz(getComputedStyle(x).backgroundColor); if (z[3] > 0.99) return z; } return [255, 255, 255, 1]; };
  return Array.from(document.querySelectorAll(secici)).map((el) => {
    const y = coz(getComputedStyle(el).color), z = zemin(el);
    const a = lum(y), b = lum(z);
    return { metin: el.textContent.trim().slice(0, 18), oran: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) };
  });
}"""

with sync_playwright() as p:
    b = p.chromium.launch()
    s = b.new_page(viewport={"width": 1600, "height": 900}, locale="tr-TR")
    hatalar = []
    s.on("pageerror", lambda x: hatalar.append(str(x)))
    s.route("**/__cu__/veri/**", karsila)
    s.route("**/__uyap_agent__/icra_guncelle**", tarama_karsila)

    def bekle(kosul, sure_ms=4000):
        """Sunucuya ulaşan isteğe bağlı koşul (istek tarayıcıdan çıkmış ama henüz karşılanmamış olabilir)."""
        for _ in range(sure_ms // 50):
            if kosul():
                return
            s.wait_for_timeout(50)
        raise AssertionError("koşul gerçekleşmedi")

    s.route("http://sahte.test/", lambda r: r.fulfill(status=200, content_type="text/html", body=SAYFA))
    s.goto("http://sahte.test/")
    s.add_style_tag(path=TEMA)
    s.add_script_tag(path=JS)
    s.evaluate("window.__cuIcraTakipAc()")
    s.wait_for_selector("#cu-icra .i-sekmeler button")
    sekmeler = s.eval_on_selector_all("#cu-icra .i-sekmeler button", "x => x.map(b => b.textContent.replace(/^[0-9]+/, '').replace(' ▾', ''))")
    assert sekmeler.index("Sorgu") == sekmeler.index("Kesinleştirme") + 1, sekmeler
    s.click("#cu-icra .i-sekmeler button:has-text('Sorgu')")
    s.wait_for_selector("#cu-icra table.dl tbody.tik")

    # Çizim: 7 satır, 15 sütun başlığı (hepsi süzgeç / sıralama düğmesi) + seçim sütunu, 11 durum kartı, 4 küme düğmesi.
    assert s.locator("#cu-icra table.dl tbody.tik").count() == 7
    assert s.locator("#cu-icra table.dl thead th").count() == 16 and s.locator("#cu-icra table.dl thead th.sec input").count() == 1
    basliklar = s.eval_on_selector_all("#cu-icra table.dl thead th button[data-dl]", "x => x.map(b => b.textContent.trim())")
    assert len(basliklar) == 15 and basliklar[4] == "Durum" and basliklar[5] == "Banka" and basliklar[-1] == "Hak", basliklar
    kartlar = s.eval_on_selector_all("#cu-icra .i-asama", "x => x.map(b => b.querySelector('.t').textContent + '=' + b.querySelector('.n').textContent)")
    assert kartlar == ["Sorgulanmadı=1", "Eksik sorgu=1", "Sırada=1", "Varlık bulundu=1", "Varlık bulunamadı=1", "Sorgu eskidi=1", "Sorgulanamadı=1",
                       "Kesinleşmesi belirsiz=0", "Kesinleşmemiş=0", "İtirazlı / durdurulmuş=0", "Pasif / beklemede=0"], kartlar
    kumeler = s.eval_on_selector_all("#cu-icra .sg-kume button", "x => x.map(b => b.textContent)")
    assert kumeler == ["Tümü", "Genel (4)", "Abonelik (2)", "Banka (1)"], kumeler
    assert "7 borçlu, 7 dosya listeleniyor" in s.inner_text("#cu-icra .i-dl-sayi")
    # Hücreler: kayıt var özetiyle, yok, sorgulanmadı (—), sorgulanamadı (ret), eskiyen sorguda gün, kurumda Firma yapılmaz.
    ilk = s.eval_on_selector_all("#cu-icra table.dl tbody.tik:first-of-type td", "x => x.map(t => t.textContent.trim())")
    assert ilk[5] == "Varlık bulundu" and ilk[6:14] == ["5", "2", "3 taşınmaz", "4/A çalışan", "2", "yok", "yok", "yok"] and ilk[14:] == ["3 gün önce", "2"], ilk
    assert s.locator("#cu-icra .sg-h.var").count() == 6 and s.locator("#cu-icra .sg-h.engel").count() == 1 and s.locator("#cu-icra .sg-yas").count() == 2
    sirket = s.eval_on_selector_all("#cu-icra table.dl tbody.tik:nth-of-type(3) td", "x => x.map(t => t.textContent.trim())")
    assert sirket[12] == "·" and sirket[13] == "yok45 gün" and sirket[5] == "Sorgu eskidi", sirket
    # Sırada bekleyen sorgular: sonucu olmayan hücre "sırada", sonucu olan hücrenin altında küçük işaret; durum "Sırada".
    murat = s.eval_on_selector_all("#cu-icra table.dl tbody.tik:nth-of-type(7) td", "x => x.map(t => t.textContent.trim())")
    assert murat[6] == "1" and murat[7] == "yok40 günsırada" and murat[11] == "sırada" and murat[15] == "0" and murat[5] == "Sırada", murat
    assert s.locator("#cu-icra .sg-h.sira").count() == 1 and s.locator("#cu-icra .sg-sira").count() == 1
    assert "hak bitti (28.11.2026)" in s.get_attribute("#cu-icra table.dl tbody.tik:nth-of-type(7) td:nth-child(12)", "title")
    assert s.inner_text("#cu-icra .sg-sira-dugme") == "Sıra (2)" and s.inner_text("#cu-icra .sg-sorgula") == "Sorgula…"
    assert "30 günden eskiyse" in s.text_content("#cu-icra .i-dl-ipucu")
    # 29.11.2026: BÜTÜN borçlular listede görünür. Kesinleşmesi belirsiz olanda sorgu önce kesinleşmeyi UYAP'ta denetler;
    # kesinleşmediği bilinen, itirazlı / durdurulmuş ve pasif borçlulara istek atılmaz. Alt satır sayılarını yazar.
    disi = s.text_content("#cu-icra .sg-disi")
    assert ("Kesinleşmesi belirsiz 520 borçlu (sorguda UYAP'ta denetlenir). İstek atılmayanlar: kesinleşmemiş 4.100 · itirazlı / durdurulmuş 37"
            " · pasif / beklemede 12. Listede olmayanlar: ipotek / rehin 3.") in disi, disi
    assert "bütün borçluları" in s.text_content("#cu-icra .i-dl-ipucu") and "onlara istek atılmaz" in s.text_content("#cu-icra .i-dl-ipucu")
    # İstek atılmayan borçlu kendi kartında; durum hücresi neden istek atılmadığını söyler.
    ENGEL = satir(108, 8, "İzmir 5. İcra Dairesi", "2026/700", "SÜRESİ İŞLEYEN BORÇLU", "genel", "kesinlesmemis", {}, uyap=False, son=None)
    ENGEL.update({"engel": "kesinlesmemis", "kesinlesme_metni": "Süre işliyor (kesinleşebileceği gün 04.12.2026)", "denetlenecek": False})
    # Kesinleşmesi belirsiz borçlu: engel yok; iş kesinleşmeyi UYAP'ta denetler.
    BELIRSIZ = satir(109, 9, "İzmir 5. İcra Dairesi", "2021/55", "BELİRSİZ BORÇLU", "genel", "belirsiz", {}, uyap=False, son=None)
    BELIRSIZ.update({"engel": None, "kesinlesme_metni": "Kesinleşmesi belirsiz: sorguda önce UYAP'ta denetlenir", "denetlenecek": True})
    SATIRLAR.extend([ENGEL, BELIRSIZ])
    # 1.12.2026: sayısı 0 olan kart gizli; yeni satırlar gelince (sekme yeniden açılınca) kart görünür.
    s.click("#cu-icra .i-sekmeler button:has-text('Sorgu')")
    s.wait_for_selector("#cu-icra .i-asama:has-text('Kesinleşmemiş'):not([hidden])")
    s.click("#cu-icra .i-asama:has-text('Kesinleşmemiş')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 1")
    assert s.inner_text("#cu-icra table.dl tbody.tik .sg-hap") == "Kesinleşmemiş"
    baslik = s.get_attribute("#cu-icra table.dl tbody.tik td:has(.sg-hap)", "title")
    assert "Süre işliyor" in baslik and "istek atılmaz" in baslik, baslik
    s.click("#cu-icra .i-asama:has-text('Kesinleşmesi belirsiz')")
    s.wait_for_function("() => (document.querySelector('#cu-icra table.dl tbody.tik .sg-hap') || {}).textContent === 'Kesinleşmesi belirsiz'")
    baslik = s.get_attribute("#cu-icra table.dl tbody.tik td:has(.sg-hap)", "title")
    assert "sorguda önce UYAP'ta denetlenir" in baslik and "istek atılmaz" not in baslik, baslik
    SATIRLAR.remove(ENGEL)
    SATIRLAR.remove(BELIRSIZ)
    s.click("#cu-icra .i-asama.on")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 7")
    # Plan: kesinleşmesi belirsiz borçlu KENDİLİĞİNDEN plana girer (iş kesinleşmeyi UYAP'ta denetler); istek atılmayanlar
    # nedenleriyle sayılır. Denetim kapatılabilir.
    PLAN_KES["kip"] = True
    s.click("#cu-icra .sg-sorgula")
    s.wait_for_selector("#cu-icra .sg-kutu .sg-istek-yok")
    kutu = s.inner_text("#cu-icra .sg-kutu")
    assert PLANLAR[-1].get("kesinlesme_denetle") is True, "denetim varsayılan açık: %s" % PLANLAR[-1]
    assert "1 borçlunun kesinleşmesi belirsiz: iş, dosyayı UYAP'tan alırken kesinleşmeyi orada denetler" in kutu and "Kesinleştirme sekmesindeki değer de güncellenir" in kutu, kutu
    assert "İstek atılmayacak: kesinleşmediği bilinen 2 borçlu · itirazlı / durdurulmuş 1 borçlu · pasif / beklemede 1 borçlu." in kutu, kutu
    assert "Kesinleşmesi belirsiz borçluları da al (1 borçlu)" in kutu and s.is_checked("#cu-icra .sg-kutu input[data-secenek=kesinlesme_denetle]"), kutu
    s.click("#cu-icra .sg-kutu input[data-secenek=kesinlesme_denetle]")
    bekle(lambda: PLANLAR[-1].get("kesinlesme_denetle") is False)
    s.wait_for_function("() => !document.querySelector('#cu-icra .sg-kutu .sg-denetlenecek') && (document.querySelector('#cu-icra .sg-kutu .sg-istek-yok') || {textContent: ''}).textContent.includes('denetim kapalı')")
    kutu = s.inner_text("#cu-icra .sg-kutu")
    assert "kesinleşmesi belirsiz 1 borçlu (denetim kapalı)" in kutu, kutu
    assert not s.is_checked("#cu-icra .sg-kutu input[data-secenek=kesinlesme_denetle]"), "seçenek yeniden çizimde korunur"
    s.click("#cu-icra .sg-kutu input[data-secenek=kesinlesme_denetle]")
    bekle(lambda: PLANLAR[-1].get("kesinlesme_denetle") is True)
    s.wait_for_selector("#cu-icra .sg-kutu .sg-denetlenecek")
    s.click("#cu-icra .sg-kutu button:has-text('Vazgeç')")
    PLAN_KES["kip"] = False
    s.screenshot(path=os.path.join(CIKTI, "sg1_liste.png"))

    # Durum kartı süzer; yeniden basınca kalkar.
    s.click("#cu-icra .i-asama:has-text('Sorgu eskidi')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 1")
    assert SORGULAR[-1].get("grup") == "eski", SORGULAR[-1]
    assert s.locator("#cu-icra .i-dl-secili .et").count() == 1, "konan süzgeç etiket olarak görünür"
    s.click("#cu-icra .i-asama.on")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 7")
    # Daire kümesi düğmesi.
    s.click("#cu-icra .sg-kume button:has-text('Abonelik')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 2")
    assert SORGULAR[-1].get("kume") == "abonelik" and s.get_attribute("#cu-icra .sg-kume button.on", "aria-pressed") == "true"
    s.click("#cu-icra .sg-kume button:has-text('Tümü')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 7")
    assert not SORGULAR[-1].get("kume")
    # Sütun başlığı süzgeci: Banka → değer listesi (adetli); "Kayıt var" seçilince sunucuya gider.
    s.click("#cu-icra table.dl thead button[data-dl='banka']")
    s.wait_for_selector("#cu-icra .i-dlp")
    secenekler = s.inner_text("#cu-icra .i-dlp")
    assert "Kayıt var" in secenekler and "Sorgulanmadı" in secenekler and "A → Z" in secenekler, secenekler
    s.screenshot(path=os.path.join(CIKTI, "sg2_banka_suzgeci.png"))
    s.click("#cu-icra .i-dlp label:has-text('Kayıt var')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 2")
    assert SORGULAR[-1].get("banka") == "var", SORGULAR[-1]
    s.keyboard.press("Escape")
    s.click("#cu-icra .i-dl-secili .et-x")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 7")
    # Sıralama: Son Sorgu (tarih sütunu gibi "Eskiden yeniye").
    s.click("#cu-icra table.dl thead button[data-dl='son']")
    s.wait_for_selector("#cu-icra .i-dlp")
    s.click("#cu-icra .i-dlp .sirala button:has-text('Eskiden yeniye')")
    s.wait_for_timeout(300)
    assert SORGULAR[-1].get("sirala") == "son" and SORGULAR[-1].get("yon") == "artan", SORGULAR[-1]
    s.keyboard.press("Escape")
    s.mouse.click(5, 5)
    # ── Toplu sorgu sırası ──
    # "Sorgula…": süzgeçteki borçlular için tahmin (UYAP'a istek yok). Türler öncelik sırasıyla, numaralı ve adetli.
    s.click("#cu-icra .sg-sorgula")
    s.wait_for_selector("#cu-icra .sg-kutu .sg-tahmin b")
    kutu = s.inner_text("#cu-icra .sg-kutu")
    assert "Sorgula — süzgeçteki 7 borçlu" in kutu and "Sıraya al ve başlat (55 sorgu)" in kutu, kutu
    turler = s.eval_on_selector_all("#cu-icra .sg-turler label", "x => x.map(l => l.textContent.trim())")
    assert len(turler) == 8 and turler[0].startswith("1. SGK") and turler[1].startswith("2. Araç") and turler[7].startswith("8. İcra Dosyası"), turler
    assert "hak harcamaz" in turler[0] and "· 7" in turler[0] and "· 6" in turler[6], turler
    assert PLANLAR[-1]["turler"] and set(PLANLAR[-1]["turler"]) == set(ONCELIK) and PLANLAR[-1]["eksik"] is True and PLANLAR[-1]["secim"] == [], PLANLAR[-1]
    assert PLANLAR[-1]["suzgec"].get("sirala") == "son", "plan listedeki sıralamayla istenir: %s" % PLANLAR[-1]
    tahmin = s.inner_text("#cu-icra .sg-tahmin")
    assert "55 sorgu sıraya alınacak: 7 borçlu, 7 dosya" in tahmin and "Bugün 42 sorgu yapılabilir; 13 sorgu" in tahmin and "en erken 2 günde" in tahmin, tahmin
    assert "UYAP yükü (bugün): yaklaşık 141 istek" in tahmin and "istekler arası 3–4 sn" in tahmin and "sırada bekleyen 1 sorgu dahil" in tahmin, tahmin
    assert "Atlanan: 3 sorgu taze (son 30 gün) · 2 sorgu zaten sırada · 1 kurum borçluda İcra Dosyası" in tahmin, tahmin
    assert "ücretli sorguya hiç girilmez" in kutu
    s.screenshot(path=os.path.join(CIKTI, "sg5_sorgula_kutusu.png"))
    # Tür kaldırılınca ve "yalnız eksik" kapatılınca tahmin yeniden istenir.
    s.click("#cu-icra .sg-turler label:has-text('Firma') input")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-kutu').textContent.includes('(49 sorgu)')")
    assert "firma" not in PLANLAR[-1]["turler"] and len(PLANLAR[-1]["turler"]) == 7
    s.click("#cu-icra .sg-secenek input")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-tahmin').textContent.includes('bugün sorgulandı')")
    assert PLANLAR[-1]["eksik"] is False
    s.click("#cu-icra .sg-secenek input")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-tahmin').textContent.includes('son 30 gün')")
    # Hiç tür kalmazsa uyarı; düğmeler kapalı.
    for _ in range(7):
        s.click("#cu-icra .sg-turler input:checked >> nth=0")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-kutu').textContent.includes('En az bir sorgu türü seçin')")
    assert s.is_disabled("#cu-icra .sg-kutu button.ana")
    s.click("#cu-icra .sg-turler label:has-text('Banka') input")
    s.click("#cu-icra .sg-turler label:has-text('1. SGK') input")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-kutu').textContent.includes('(14 sorgu)')")
    s.click("#cu-icra .sg-kutu button:has-text('Vazgeç')")
    assert s.locator("#cu-icra .sg-kutu").count() == 0
    # Seçim: satır kutusu dosya kartını açmaz; sayaçta görünür; plan yalnız seçilenler için istenir.
    s.click("#cu-icra table.dl tbody.tik:nth-of-type(2) td.sec input")
    s.click("#cu-icra table.dl tbody.tik:nth-of-type(4) td.sec input")
    assert s.locator("#cu-icra .i-panel").count() == 0 and not DOSYA_ISTEKLERI, "seçim kutusu dosya kartını açmaz"
    assert "2 seçili" in s.inner_text("#cu-icra .i-dl-sayi")
    s.click("#cu-icra .sg-sorgula")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-kutu').textContent.includes('(4 sorgu)')")
    assert "Sorgula — seçili 2 borçlu" in s.inner_text("#cu-icra .sg-kutu")
    assert len(PLANLAR[-1]["secim"]) == 2 and sorted(PLANLAR[-1]["turler"]) == ["banka", "sgk"], PLANLAR[-1]
    # Başlık kutusu sayfadakilerin hepsini seçer; plan yenilenir.
    s.click("#cu-icra table.dl thead th.sec input")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-kutu').textContent.includes('seçili 7 borçlu')")
    bekle(lambda: len(PLANLAR[-1]["secim"]) == 7)
    s.click("#cu-icra .i-dl-sayi .i-dahasi")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-kutu').textContent.includes('süzgeçteki 7 borçlu')")
    bekle(lambda: PLANLAR[-1]["secim"] == [])
    assert s.locator("#cu-icra td.sec input:checked").count() == 0
    # "Yalnız sıraya al": UYAP'a istek atılmaz; sıra düğmesi artar.
    s.click("#cu-icra .sg-kutu button:has-text('Yalnız sıraya al')")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-sira-dugme').textContent === 'Sıra (16)'")
    assert len(SIRALAMALAR) == 1 and sorted(SIRALAMALAR[0]["turler"]) == ["banka", "sgk"] and not TARAMALAR and s.locator("#cu-icra .sg-kutu").count() == 0
    # "Sıra" kutusu: bugün yapılabilecekler, sonraya kalanlar, bugünkü sonuç ve nedenler.
    s.click("#cu-icra .sg-sira-dugme")
    s.wait_for_selector("#cu-icra .sg-kutu")
    kutu = s.inner_text("#cu-icra .sg-kutu")
    assert "Sorgu sırası — 16 sorgu bekliyor (3 dosya)" in kutu and "12 sorgu bugün yapılabilir (1 dosya): yaklaşık 9 istek" in kutu, kutu
    assert "4 sorgu günlük hak dolduğu için sonraki günlere kalıyor (2 dosyanın bugünkü hakkı bitti)" in kutu and "Bekleyenler: Araç 1 · Posta Çeki 15" in kutu, kutu
    assert "Bugünkü sonuç: 40 sorgu yapıldı, 3 atlandı, 1 hata." in kutu and "Devam et (12 sorgu)" in kutu, kutu
    s.click("#cu-icra .sg-kutu summary")
    assert "Atlandı: UYAP'ta takibi kesinleşmiş görünmüyor (3)" in s.inner_text("#cu-icra .sg-kutu details")
    s.screenshot(path=os.path.join(CIKTI, "sg6_sira_kutusu.png"))
    # "Devam et": toplu tarama "sorgu" moduyla başlar; ilerleme panelde; bitince liste yenilenir, sıra düğmesi güncellenir.
    liste_once = len(SORGULAR)
    s.click("#cu-icra .sg-kutu button:has-text('Devam et')")
    s.wait_for_selector("#cu-icra .i-gt [role=progressbar]")
    assert TARAMALAR == [{"mod": "sorgu"}], TARAMALAR
    panel = s.inner_text("#cu-icra .i-gt")
    assert "Sıradaki sorgular yapılıyor — Sorgu sırası · 7 dosya" in panel and "12 / 46" in panel and "12 sorgu yapıldı" in panel and "dosya alındı" not in panel, panel
    assert s.is_disabled("#cu-icra .sg-sorgula") is False
    s.screenshot(path=os.path.join(CIKTI, "sg7_calisiyor.png"))
    s.wait_for_function("() => (document.querySelector('#cu-icra .i-gt') || {}).textContent && document.querySelector('#cu-icra .i-gt').textContent.includes('Tamamlandı: 40 sorgu')", timeout=15000)
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-sira-dugme').textContent === 'Sıra (6)'")
    assert len(SORGULAR) > liste_once, "tarama bitince liste yenilenir"
    assert "SGK: 7 sorgu — 3 kayıt var, 4 kayıt yok" in s.inner_text("#cu-icra .i-gt")
    s.click("#cu-icra .i-gt button:has-text('Kapat')")
    # "Sıraya al ve başlat": sıraya yazar ve taramayı başlatır.
    s.click("#cu-icra .sg-sorgula")
    s.wait_for_selector("#cu-icra .sg-kutu .sg-tahmin b")
    s.click("#cu-icra .sg-kutu button.ana")
    s.wait_for_selector("#cu-icra .i-gt [role=progressbar]")
    assert len(SIRALAMALAR) == 2 and len(TARAMALAR) == 2 and s.locator("#cu-icra .sg-kutu").count() == 0
    # Yalnız kapsamın dosyaları başlatılır (bütün sıra değil).
    assert TARAMALAR[1] == {"mod": "sorgu", "dosyalar": list(range(1, 8))}, TARAMALAR
    s.wait_for_function("() => document.querySelector('#cu-icra .i-gt').textContent.includes('Tamamlandı: 40 sorgu')", timeout=15000)
    s.click("#cu-icra .i-gt button:has-text('Kapat')")
    # 02.12.2026: yeni sorgu yok ama kapsamın kalemleri sırada → "Sıradakileri başlat" yalnız o dosyaları başlatır.
    PLAN_SIRA["yalniz"] = True
    s.click("#cu-icra .sg-sorgula")
    s.wait_for_selector("#cu-icra .sg-kutu .sg-tahmin b")
    kutu = s.inner_text("#cu-icra .sg-kutu")
    assert "3 sorgu bu dosyalarda zaten sırada" in kutu and "1 sorgu günlük hak" in kutu and "Sıradakileri başlat (3 sorgu)" in kutu, kutu
    assert s.is_disabled("#cu-icra .sg-kutu button:has-text('Yalnız sıraya al')")
    s.screenshot(path=os.path.join(CIKTI, "sg7b_siradakileri_baslat.png"))
    s.click("#cu-icra .sg-kutu button.ana")
    s.wait_for_selector("#cu-icra .i-gt [role=progressbar]")
    assert len(SIRALAMALAR) == 2 and TARAMALAR[-1] == {"mod": "sorgu", "dosyalar": [11, 12]}, TARAMALAR
    s.wait_for_function("() => document.querySelector('#cu-icra .i-gt').textContent.includes('Tamamlandı: 40 sorgu')", timeout=15000)
    s.click("#cu-icra .i-gt button:has-text('Kapat')")
    PLAN_SIRA["yalniz"] = False
    # Sırayı boşaltma: iki adımlı (tarayıcı onay penceresi yok).
    s.click("#cu-icra .sg-sira-dugme")
    s.wait_for_selector("#cu-icra .sg-kutu")
    s.click("#cu-icra .sg-kutu button:has-text('Sırayı boşalt')")
    assert "6 sorgu sıradan çıkarılacak" in s.inner_text("#cu-icra .sg-kutu") and not BOSALTMALAR
    s.click("#cu-icra .sg-kutu button:has-text('Vazgeç')")
    assert "Devam et" in s.inner_text("#cu-icra .sg-kutu") and not BOSALTMALAR
    s.click("#cu-icra .sg-kutu button:has-text('Sırayı boşalt')")
    s.click("#cu-icra .sg-kutu button:has-text('Evet, sırayı boşalt')")
    s.wait_for_function("() => !document.querySelector('#cu-icra .sg-sira-dugme') && !document.querySelector('#cu-icra .sg-kutu')")
    assert len(BOSALTMALAR) == 1

    # ── Alt sekmeler: "Tümü" + tür başına kayıt listesi ──
    alt = s.eval_on_selector_all("#cu-icra .sg-alt button", "x => x.map(b => b.querySelector('span').textContent)")
    assert alt == ["Tümü", "Banka", "Araç", "Tapu", "SGK", "SGK Haciz", "Posta Çeki", "Firma", "İcra Dosyası"], alt
    assert s.get_attribute("#cu-icra .sg-alt button.on", "data-alt") == "tumu"
    s.click("#cu-icra .sg-alt button[data-alt=arac]")
    s.wait_for_selector("#cu-icra table.sgt-tur tbody.sgt-dosya")
    # Açılışta yalnız kaydı bulunan satırlar istenir; süzgeç etiket olarak görünür.
    assert TUR_SORGULARI[-1].get("tur") == "arac" and TUR_SORGULARI[-1].get("grup") == "var", TUR_SORGULARI[-1]
    assert s.get_attribute("#cu-icra .sg-alt button.on", "data-alt") == "arac" and s.inner_text("#cu-icra .sg-alt button[data-alt=arac] small") == "2"
    basliklar = s.eval_on_selector_all("#cu-icra table.sgt-tur thead th button[data-dl]", "x => x.map(b => b.textContent.trim())")
    assert basliklar == ["İcra Dairesi", "Dosya No", "Alacaklı", "Borçlu", "Durum", "Plaka", "Araç", "Yıl", "Üzerindeki Hacizler", "Yakalama", "Haciz Konursa Sıra", "Sorgu"], basliklar
    assert "3 satır · 2 borçlu, 2 dosya" in s.inner_text("#cu-icra .i-dl-sayi")
    # Dosya başına grup: ilk dosyada iki araç; ikinci satırda dosya ve borçlu hücreleri soluk.
    assert s.locator("#cu-icra table.sgt-tur tbody.sgt-dosya").count() == 2 and s.locator("#cu-icra table.sgt-tur tbody.sgt-dosya:first-of-type tr").count() == 2
    ilk = s.eval_on_selector_all("#cu-icra table.sgt-tur tbody.sgt-dosya:first-of-type tr:first-child td", "x => x.map(t => t.textContent.trim())")
    assert ilk == ["İzmir 3. İcra Dairesi", "2025/4411", "ÖRNEK BANKASI A.Ş.", "AYŞE YILDIZ", "Kayıt var", "35 TST 001", "RENAULT CLIO", "2018",
                   "haczimiz 2. sırada (21.10.2026) · 1 rehin", "Var", "—", "3 gün önce"], ilk
    assert s.locator("#cu-icra table.sgt-tur tbody.sgt-dosya:first-of-type tr.ek td.tekrar").count() == 4
    assert "Haczimiz var: 2. sırada" in s.get_attribute("#cu-icra table.sgt-tur tbody.sgt-dosya:first-of-type tr:first-child td:nth-child(11)", "title")
    # Kartlar: dört durum + "Sorgu eskidi"; "Kayıt var" basılı.
    kartlar = s.eval_on_selector_all("#cu-icra .i-asama", "x => x.map(b => b.querySelector('.t').textContent + '=' + b.querySelector('.n').textContent + (b.classList.contains('on') ? '*' : ''))")
    assert kartlar == ["Kayıt var=3*", "Kayıt yok=1", "Sorgulanmadı=1", "Sorgulanamadı=1", "Sorgu eskidi=1"], kartlar
    assert "Durum:" in s.inner_text("#cu-icra .i-dl-secili") and "Kayıt var" in s.inner_text("#cu-icra .i-dl-secili")
    s.screenshot(path=os.path.join(CIKTI, "sg8_arac_alt_sekmesi.png"))
    # "Sorgu eskidi": görünen durumun içinde eskiyenler (durum süzgeci kalır); eskimiş sorgunun kaydı işaretlenir.
    s.click("#cu-icra .i-asama:has-text('Sorgu eskidi')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.sgt-tur tbody tr').length === 1")
    assert TUR_SORGULARI[-1].get("yas") == "eski" and TUR_SORGULARI[-1].get("grup") == "var", TUR_SORGULARI[-1]
    assert s.inner_text("#cu-icra table.sgt-tur .sg-yas") == "eskidi" and "45 gün önce" in s.inner_text("#cu-icra table.sgt-tur tbody tr td:nth-child(12)")
    s.click("#cu-icra .i-asama:has-text('Sorgu eskidi')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.sgt-tur tbody tr').length === 3")
    # Türe özgü sütunun başlık süzgeci (kodlu): etiketler sunucudan; seçim sunucuya gider.
    s.click("#cu-icra table.sgt-tur thead button[data-dl='haciz']")
    s.wait_for_selector("#cu-icra .i-dlp")
    secenekler = s.inner_text("#cu-icra .i-dlp")
    assert "Hacizsiz" in secenekler and "Haczimiz var" in secenekler and "Başka haciz / rehin var" in secenekler, secenekler
    s.click("#cu-icra .i-dlp label:has-text('Hacizsiz')")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.sgt-tur tbody tr').length === 1")
    assert TUR_SORGULARI[-1].get("haciz") == "temiz" and TUR_SORGULARI[-1].get("sira") == "grup,haciz", TUR_SORGULARI[-1]
    s.keyboard.press("Escape")
    s.click("#cu-icra .i-dl-secili .et:has-text('Üzerindeki Hacizler') .et-x")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.sgt-tur tbody tr').length === 3")
    # Sayısal sütun: sıralama adları sayıya göre.
    s.click("#cu-icra table.sgt-tur thead button[data-dl='hsira']")
    s.wait_for_selector("#cu-icra .i-dlp")
    assert "Küçükten büyüğe" in s.inner_text("#cu-icra .i-dlp .sirala") and "A → Z" not in s.inner_text("#cu-icra .i-dlp .sirala")
    s.click("#cu-icra .i-dlp .sirala button:has-text('Küçükten büyüğe')")
    bekle(lambda: TUR_SORGULARI[-1].get("sirala") == "hsira" and TUR_SORGULARI[-1].get("yon") == "artan")
    s.keyboard.press("Escape")
    s.mouse.click(5, 5)
    # Karşıtlık (tür listesine özgü öğeler), bütün temalarda.
    for tema in ["armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "uyap", "koyu"]:
        s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
        s.wait_for_timeout(60)
        for secici in ["#cu-icra .sg-alt .i-d.on span", "#cu-icra .sg-alt .i-d:not(.on) span", "#cu-icra .sg-alt .i-d.on small", "#cu-icra .sg-alt .i-d:not(.on) small",
                       "#cu-icra table.sgt-tur td.tekrar", "#cu-icra table.sgt-tur td.ana-kayit", "#cu-icra table.sgt-tur td.genis", "#cu-icra table.sgt-tur td.say"]:
            for o in s.evaluate(KARSITLIK, secici):
                assert o["oran"] >= 4.5, "karşıtlık %s %s: %.2f (%s)" % (tema, secici, o["oran"], o["metin"])
    s.evaluate("document.documentElement.setAttribute('data-cu-tema', 'armonia')")
    # "Kayıt var" kaldırılınca kayıtsız borçlular da görünür: kayıt yok, sırada, sorgulanamadı.
    s.click("#cu-icra .i-asama.on")
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.sgt-tur tbody tr').length === 6")
    assert "grup" not in TUR_SORGULARI[-1], TUR_SORGULARI[-1]
    assert s.locator("#cu-icra table.sgt-tur .sg-h.sira").count() == 1
    assert "EGM ile bağlantı kurulamadı" in s.get_attribute("#cu-icra table.sgt-tur tbody.sgt-dosya:last-of-type td:nth-child(5)", "title")
    # "Araç sorgula…": plan alt sekmenin süzgeciyle ve yalnız bu tür için istenir; tür kutuları yoktur.
    assert s.inner_text("#cu-icra .sg-sorgula") == "Araç sorgula…"
    s.click("#cu-icra .sg-sorgula")
    s.wait_for_selector("#cu-icra .sg-kutu .sg-tahmin b")
    kutu = s.inner_text("#cu-icra .sg-kutu")
    assert "Araç sorgula — süzgeçteki 4 borçlu" in kutu and "Bu alt sekmede yalnız Araç sorgulanır" in kutu and "Sıraya al ve başlat (4 sorgu)" in kutu, kutu
    assert s.locator("#cu-icra .sg-kutu .sg-turler").count() == 0
    assert PLANLAR[-1].get("alt") == "arac" and "turler" not in PLANLAR[-1] and PLANLAR[-1]["suzgec"].get("sirala") == "hsira", PLANLAR[-1]
    s.screenshot(path=os.path.join(CIKTI, "sg9_arac_sorgula.png"))
    s.click("#cu-icra .sg-kutu button:has-text('Yalnız sıraya al')")
    bekle(lambda: len(SIRALAMALAR) == 3 and SIRALAMALAR[-1].get("alt") == "arac")
    s.wait_for_function("() => !document.querySelector('#cu-icra .sg-kutu')")
    # "Tümü"ye dönüş: borçlu başına liste, kendi süzgeciyle.
    tum_once = len(SORGULAR)
    s.click("#cu-icra .sg-alt button[data-alt=tumu]")
    s.wait_for_function("() => !document.querySelector('#cu-icra table.sgt-tur') && document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 7")
    assert len(SORGULAR) > tum_once and s.inner_text("#cu-icra .sg-sorgula") == "Sorgula…"
    # Alt sekmeye dönünce süzgeci ve sıralaması korunur.
    s.click("#cu-icra .sg-alt button[data-alt=arac]")
    s.wait_for_selector("#cu-icra table.sgt-tur tbody.sgt-dosya")
    assert TUR_SORGULARI[-1].get("sirala") == "hsira" and "grup" not in TUR_SORGULARI[-1], TUR_SORGULARI[-1]
    s.click("#cu-icra .sg-alt button[data-alt=tumu]")
    s.wait_for_function("() => !document.querySelector('#cu-icra table.sgt-tur') && document.querySelectorAll('#cu-icra table.dl tbody.tik').length === 7")

    # Satıra basınca dosya kartı açılır.
    s.click("#cu-icra table.dl tbody.tik:first-of-type td:nth-child(5)")
    s.wait_for_selector("#cu-icra .i-panel")
    assert DOSYA_ISTEKLERI and DOSYA_ISTEKLERI[-1] in ("1", "7"), DOSYA_ISTEKLERI
    s.screenshot(path=os.path.join(CIKTI, "sg3_dosya_karti.png"))
    s.click("#cu-icra .sg-sorgula")
    s.wait_for_selector("#cu-icra .sg-kutu .sg-tahmin b")

    # Karşıtlık: yeni öğeler, bütün temalarda (yazı / ilk saydam olmayan zemin; eşik 4.5).
    en_dusuk = {}
    for tema in ["armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "uyap", "koyu"]:
        s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
        s.wait_for_timeout(60)
        for secici in ["#cu-icra .sg-h.var", "#cu-icra .sg-h.yok", "#cu-icra .sg-h.engel", "#cu-icra .sg-yas", "#cu-icra .sg-hap",
                       "#cu-icra .sg-kume .i-d.on", "#cu-icra .sg-kume .i-d:not(.on)", "#cu-icra .i-asama .n", "#cu-icra .i-asama .t",
                       "#cu-icra .sg-h.sira", "#cu-icra .sg-sira", "#cu-icra .sg-kutu .sg-tahmin div", "#cu-icra .sg-kutu .sg-tahmin b",
                       "#cu-icra .sg-turler label > span", "#cu-icra .sg-turler small", "#cu-icra .sg-secenek small", "#cu-icra .sg-kutu .i-gt-not"]:
            # Birincil düğmeler (.i-d.ana) programın ortak bileşenidir, burada taranmaz ("gunbatimi" temasında vurgu
            # zemininde beyaz yazı 4,19: bu sekmeye özgü değil, temanın vurgu rengi).
            for o in s.evaluate(KARSITLIK, secici):
                anahtar = secici.replace("#cu-icra ", "")
                if o["oran"] < en_dusuk.get(anahtar, (99, ""))[0]:
                    en_dusuk[anahtar] = (round(o["oran"], 2), tema + ": " + o["metin"])
        if tema in ("koyu", "gunes"):
            s.screenshot(path=os.path.join(CIKTI, "sg4_tema_%s.png" % tema))
    for k, v in en_dusuk.items():
        print("  en düşük karşıtlık %-32s %5.2f  (%s)" % (k, v[0], v[1]))
    dusuk = {k: v for k, v in en_dusuk.items() if v[0] < 4.5}
    assert not dusuk, "karşıtlık 4.5'in altında: %s" % dusuk
    assert not hatalar, hatalar
    b.close()
print("Sorgu sekmesi tarayıcı denemesi geçti: %d liste isteği, %d tür listesi isteği, %d dosya isteği, %d tahmin, %d sıraya alma, %d başlatma"
      % (len(SORGULAR), len(TUR_SORGULARI), len(DOSYA_ISTEKLERI), len(PLANLAR), len(SIRALAMALAR), len(TARAMALAR)))
