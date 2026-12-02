# İcra Takip Süreçleri → Haciz sekmesi: sahte uçlarla tarayıcı denemesi (29.11.2026). Sonda dosya penceresi (30.11.2026).
# İki görünüm ("Bekleyen süreler" açılışta ve eski bekleyişler hariç; "Tümü"), durum kartları, tür düğmeleri, sütun
# süzgeci ve sıralama, dosya grupları ve seçim, "Haciz durumu…" plan kutusu (süzgeçteki / seçili dosyalar) ve iş başlatma,
# satırdan dosya kartı; ardından yeni öğelerin (adım tonları, "istek atılmaz" işareti, durum hapı) bütün temalarda
# yazı / zemin karşıtlığı.
# Çalıştırma: python araclar/icra_haciz_sekmesi_test.py uyap_core/enjekte/icra.js <çıktı klasörü> uyap_core/enjekte/tema.css
import json, os, sys, urllib.parse
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8")
JS, CIKTI, TEMA = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(CIKTI, exist_ok=True)

GRUPLAR = [("karar", "Karar bekleniyor", "bilgi"), ("islem", "Sonuç bekleniyor", "mor"), ("red", "Reddedildi", "kritik"),
           ("var", "Haciz uygulandı", "iyi"), ("uzere", "Düşmek üzere", "uyari"), ("dustu", "Haciz düşmüş", "kritik"),
           ("okunmadi", "Belge okunmadı", "notr"), ("kaldirildi", "Kaldırıldı", "notr"), ("talep", "Eski tür talep", "notr")]
BEK_GRUPLAR = [("gecikti", "Süresi geçti", "kritik"), ("surede", "Süresi içinde", "bilgi"), ("dusme", "Haciz düşmek üzere", "uyari"),
               ("belirsiz", "Süre kesin değil", "notr"), ("eski", "Eski kayıt", "notr")]
VAR_GRUPLAR = [("konabilir", "Haciz konabilir", "bilgi"), ("yeniden", "Yeniden haciz", "kritik"), ("belirsiz", "Belirsiz", "notr"), ("surecte", "Süreçte", "mor"),
               ("hacizli", "Hacizli", "iyi"), ("uzere", "Düşmek üzere", "uyari"), ("yok", "Sorguda yok", "notr")]
VAR_ACILIS = "konabilir\nyeniden"
TURLER = [("arac", "Araç"), ("tasinmaz", "Taşınmaz"), ("banka", "Banka"), ("maas", "Maaş / SGK"), ("diger", "Diğer")]
KUMELER = [("genel", "Genel"), ("abonelik", "Abonelik"), ("banka", "Banka")]


def sutun(k, ad, kodlu=False, sayi=False, tarih=False, genis=False):
    return {"k": k, "ad": ad, "kodlu": kodlu, "sayi": sayi, "tarih": tarih, "genis": genis}


TUMU_SUTUN = [sutun("tur", "Tür", kodlu=True), sutun("konu", "Konu", genis=True), sutun("talep", "Talep / karar", kodlu=True, sayi=True, tarih=True),
              sutun("islem", "İşlem", genis=True), sutun("sonuc", "Sonuç", genis=True), sutun("son_gun", "Son gün", sayi=True, tarih=True)]
BEK_SUTUN = [sutun("tur", "Tür", kodlu=True), sutun("konu", "Konu", genis=True), sutun("beklenen", "Beklenen", kodlu=True),
             sutun("baslangic", "Başlangıç", sayi=True, tarih=True), sutun("son", "Son gün", sayi=True, tarih=True),
             sutun("kalan", "Kalan", sayi=True), sutun("kontrol", "Son kontrol", sayi=True, tarih=True)]
VAR_SUTUN = [sutun("tur", "Tür", kodlu=True), sutun("konu", "Varlık", genis=True), sutun("neden", "Neden / son adım", genis=True), sutun("hsira", "Sıra", sayi=True),
             sutun("haciz", "Haciz günü", sayi=True, tarih=True), sutun("son_gun", "Son gün", sayi=True, tarih=True), sutun("uyari", "Uyarı", kodlu=True),
             sutun("degisim", "Önceki sorguya göre", kodlu=True), sutun("sorgu", "Sorgu günü", sayi=True, tarih=True)]
VAR_DUZEN = ["birim", "dosya_no", "borclu", "tur", "konu", "neden", "grup", "son_gun", "hsira", "uyari", "degisim", "sorgu", "haciz", "alacakli"]
DOSYALAR = {1: ("İzmir 3. İcra Dairesi", "2025/4411", ["AYŞE YILDIZ"], ""),
            2: ("Manisa 2. İcra Dairesi", "2024/2210", ["KAYA İNŞAAT LTD. ŞTİ.", "MEHMET KAYA"], "durmus"),
            3: ("Denizli İcra Dairesi", "2025/9009", ["HASAN ÇELİK"], "")}


def a(m="", ek="", ton=""):
    return {"m": m, "ek": ek, "ton": ton}


def satir(z, dosya, tur, tg, grup, alanlar, gruplar, karar=""):
    birim, no, borclular, istek = DOSYALAR[dosya]
    return {"z": z, "dosya": dosya, "birim": birim, "dosya_no": no, "alacaklilar": ["ÖRNEK BANKASI A.Ş."], "borclular": borclular, "kume": "genel",
            "tur": tur, "tg": tg, "grup": grup, "grup_etiket": {k: e for k, e, _ in gruplar}[grup], "istek": istek, "alan": alanlar, "_karar": karar}


TUMU = [
    satir(11, 1, "arac", "arac", "var", [a("Araç"), a("35 TST 001"), a(), a("Mahrumiyet eklendi 12.03.2026", "", "iyi"),
                                        a("Haciz uygulandı", "", "iyi"), a("12.03.2027", "Haciz günü 12.03.2026")], GRUPLAR, "yok"),
    satir(12, 1, "tasinmaz", "tasinmaz", "uzere", [a("Taşınmaz"), a("İZMİR / BORNOVA / ERZENE / 1234/5"), a("03.01.2026 → Kabul", "Portal haciz talebi (evrak no 41)", "iyi"),
                                                 a("Şerh yazısı 03.01.2026", "", "iyi"),
                                                 a("Tapu: şerh işlendi 05.01.2026", "", "iyi"), a("05.01.2027", "38 gün kaldı", "uyari")], GRUPLAR, "kabul"),
    satir(13, 1, "banka", "banka", "islem", [a("Banka"), a("A BANKASI, B BANKASI +1", "3 muhatap"), a(),
                                            a("3 tebligat: 2 tebliğ, 1 iade", "B BANKASI: iade döndü", "kritik"), a("1/3 cevap", "", "bekle"), a()], GRUPLAR, "yok"),
    satir(21, 2, "banka", "banka", "red", [a("Banka"), a(), a("30.05.2026 → Ret 02.06.2026", "", "kritik"), a(),
                                          a("Ret gerekçesi: Borçlu hakkında tedbir kararı", "", "kritik"), a()], GRUPLAR, "ret"),
    satir(31, 3, "maas", "maas", "karar", [a("Maaş"), a(), a("20.11.2026 → karar bekleniyor (9 gündür)", "", "bekle"), a(), a(), a()], GRUPLAR, "bekleniyor"),
    satir(32, 3, "genel", "diger", "talep", [a("Genel talep"), a(), a("01.02.2021 → eski tür talep", "Eski tür talep"), a(), a(), a()], GRUPLAR, "eski"),
]
BEKLEYEN = [
    satir(21, 2, "maas", "maas", "eski", [a("Maaş"), a("ESKİ İŞVEREN LTD"), a("Cevap"), a("01.02.2024"), a("11.02.2024"), a("1022 gün geçti", "", "kritik"), a()], BEK_GRUPLAR),
    satir(31, 3, "maas", "maas", "gecikti", [a("Maaş"), a(), a("Karar (tensip)"), a("20.11.2026"), a("25.11.2026"), a("4 gün geçti", "", "kritik"), a("27.11.2026")], BEK_GRUPLAR),
    satir(13, 1, "banka", "banka", "surede", [a("Banka"), a("A BANKASI, B BANKASI +1"), a("Cevap"), a("24.11.2026"), a("04.12.2026"), a("5 gün"), a("28.11.2026")], BEK_GRUPLAR),
    satir(12, 1, "tasinmaz", "tasinmaz", "dusme", [a("Taşınmaz"), a("İZMİR / BORNOVA / ERZENE / 1234/5"), a("Haczin düşmesi"), a("05.01.2026"), a("05.01.2027"),
                                                 a("38 gün", "", ""), a("28.11.2026")], BEK_GRUPLAR),
]
# "Haciz konabilir": satır = sorguda bulunan varlık. Sütunlar: tür, varlık, neden, sıra, haciz günü, son gün, uyarı, değişim, sorgu günü.
VARLIK = [
    satir(0, 1, "arac", "arac", "konabilir", [a("Araç"), a("34 YNI 001", "MARKA 2019"), a("Bu sorguda ilk kez çıktı. Sorguda haczimiz yok"), a(), a(), a(), a(),
                                             a("Yeni çıktı", "Önceki sorgu: 20.10.2026. Son sorgu: 28.11.2026.", "iyi"), a("28.11.2026")], VAR_GRUPLAR),
    satir(0, 1, "arac", "arac", "yeniden", [a("Araç"), a("06 XYZ 789", "MARKA 2015"), a("Önceki sorguda haczimiz vardı (12.05.2026); bu sorguda yok", "", "kritik"), a(), a(), a(),
                                           a("Önceki sorgudaki haczimiz yok", "20.10.2026 sorgusundaki haczimiz 28.11.2026 sorgusunda görünmüyor.", "uyari"),
                                           a("Haczimiz kayboldu", "", "kritik"), a("28.11.2026")], VAR_GRUPLAR),
    satir(11, 1, "arac", "arac", "hacizli", [a("Araç"), a("35 TST 001"), a("Haciz uygulandı: Mahrumiyet eklendi 12.03.2026", "", "iyi"), a("2.", "Öteki şerhler: 1 kamu haczi"),
                                            a("12.03.2026"), a("12.03.2027", "103 gün kaldı."), a(), a("Değişmedi"), a("28.11.2026")], VAR_GRUPLAR),
    satir(13, 1, "banka", "banka", "surecte", [a("Banka"), a("A BANKASI A.Ş."), a("Tebliğ edildi 24.11.2026; cevap bekleniyor", "", "bekle"), a(), a("24.11.2026"), a(), a(),
                                              a("İlk sorgu"), a("28.11.2026")], VAR_GRUPLAR),
    satir(0, 3, "banka", "banka", "konabilir", [a("Banka"), a("D BANKASI A.Ş."), a("Bu bankaya haciz ihbarnamesi gitmemiş"), a(), a(), a(), a(), a("İlk sorgu"), a("29.11.2026")], VAR_GRUPLAR),
    satir(31, 3, "maas", "maas", "belirsiz", [a("Maaş"), a("ÖRNEK İŞVEREN A.Ş."), a("Dosyada 1 maaş haczi adımı var; hangi işveren olduğu bilinmiyor (belge okununca kesinleşir)"), a(), a(), a(), a(),
                                             a("İlk sorgu"), a("29.11.2026")], VAR_GRUPLAR),
]
# Son araç sorgusundaki araç (sorgu_varlik::arac_sonuclari biçimi): iki haczimiz; eskisi geçerli değil.
ARAC_BILGISI = {"id": 7, "plaka": "35YNL002", "plaka_maskeli": "35***02", "marka": "MARKA X", "ticari_ad": "", "model_yili": "2018", "cins": "OTOMOBİL", "renk": "BEYAZ",
                "egm_hata": "", "ayrinti_hatasi": "", "bizim_haciz": "10.01.2026", "bizim_dustu": False, "sira": 3, "kamu": 1, "rehin": 0, "yakalama": False,
                "icra_gecerli": 1, "icra_dusmus": 0, "ihtiyati": 0, "tedbir": 0, "bagli": False, "otopark": [],
                "serhler": [{"ad": "HACİZ", "sinif": "icra", "kurum": "", "birim": "LİSTE DENEME İCRA DAİRESİ", "evrak": "2026-902 E", "dosya_no": "2026/902", "tarih": "01.03.2024", "tutar": None,
                             "gecerli": False, "korumali": False, "bizim": True, "bagli": False, "sira": None},
                            {"ad": "HACİZ", "sinif": "kamu", "kurum": "GELİR İDARESİ", "birim": "ÖRNEK VERGİ DAİRESİ", "evrak": "1234567890A1234567", "dosya_no": None,
                             "tarih": "01.02.2025", "tutar": 15000.5, "gecerli": True, "korumali": False, "bizim": False, "bagli": False, "sira": 1},
                            {"ad": "HACİZ", "sinif": "icra", "kurum": "", "birim": "BAŞKA İCRA DAİRESİ", "evrak": "2025-10 E", "dosya_no": "2025/10", "tarih": "05.05.2025", "tutar": None,
                             "gecerli": True, "korumali": False, "bizim": False, "bagli": False, "sira": 2},
                            {"ad": "HACİZ", "sinif": "icra", "kurum": "", "birim": "LİSTE DENEME İCRA DAİRESİ", "evrak": "2026-902 E", "dosya_no": "2026/902", "tarih": "10.01.2026", "tutar": None,
                             "gecerli": True, "korumali": False, "bizim": True, "bagli": False, "sira": 3}]}
LISTE_SORGULARI, KIMLIK_SORGULARI, TAHMINLER, TARAMALAR, DOSYA_ISTEKLERI, KART_ISTEKLERI = [], [], [], [], [], []
POSTLAR, BAG_ISTEKLERI = [], []
# Dosya penceresi 2. aşama: tek dosya işi (`mali: true`) ve kayıtlı hesap / tahsilat.
DOSYA_ISI = {"govdeler": [], "yoklama": 0}
# İşe bağlı belge (02.12.2026; evrak_belge.rs biçimi): talep kayıtlı, tensip UYAP'tan gelir.
BELGE_SORGULARI = []
BELGE = {"tensip": False, "liste_sorgu": 0}
EVRAK_LISTESI = {"alim": "01.12.2026 10:00", "evraklar": [
    {"no": 11, "tur": "Tensip Zaptı", "aciklama": "Karar/Kabul", "tarih": "20.11.2026 15:00", "sira": "2026-11-20 15:00", "gonderen": "", "ek": 1, "kayitli": False},
    {"no": 10, "tur": "Avukat Portal Haciz Talebi", "aciklama": "Banka Haczi Talebi, ", "tarih": "20.11.2026 09:00", "sira": "2026-11-20 09:00", "gonderen": "Ayşe Avukat", "ek": 0, "kayitli": True}]}
TALEP_BELGE = {"var": True, "no": 10, "tur": "Avukat Portal Haciz Talebi", "bicim": "udf", "alim": "01.12.2026 10:00",
               "metin": "Borçlunun bankalardaki hak ve alacaklarına haciz konulmasını talep ederim.",
               "evrak": {"tur": "Avukat Portal Haciz Talebi", "aciklama": "Banka Haczi Talebi, ", "tarih": "20.11.2026 09:00"}, "okunan": None}
TENSIP_BELGE = {"var": True, "no": 11, "tur": "Tensip Zaptı", "bicim": "udf", "alim": "02.12.2026 15:10",
                "metin": "Dosya ve 20/11/2026 tarihli talep incelendi. 1-Borçlunun bankalardaki hak ve alacaklarına haciz konulması talebinin KABULÜNE karar verildi.",
                "evrak": {"tur": "Tensip Zaptı", "aciklama": "Karar/Kabul", "tarih": "20.11.2026 15:00"},
                "okunan": {"tur": "tensip", "karar": "kabul", "talep_gunu": "2026-11-20", "kararlar": [{"kalem": "Banka", "karar": "kabul", "gerekce": ""}]}}
MALI = {"alindi": False, "istek": 0, "safahat": False}
# Banka haczi (01.12.2026): sınamanın sonunda borçluya olumlu banka sorgusu eklenir.
BANKA = {"v": False}
TALEP_TURLERI = {"zaman": "01.12.2026 23:10", "uyarilar": [], "secenekler": {"kapanma": [{"value": 7, "name": "Haricen Tahsil"}]}, "turler": [
    {"grup": "0", "kod": 0, "ad": "Araç Haczi", "uzun_ad": "Araç Haczi Talebi", "masraf": 0, "destek": False},
    {"grup": "0", "kod": 4, "ad": "Banka Haczi", "uzun_ad": "Banka Haczi Talebi", "masraf": 28.7, "destek": False},
    {"grup": "2", "kod": 13, "ad": "Dosya Hesabı", "uzun_ad": "Dosya Hesabının Yapılması", "masraf": 0, "destek": True},
    {"grup": "2", "kod": 26, "ad": "Dosyanın Kapatılması", "uzun_ad": "Dosyanın Kapatılması", "masraf": 0, "destek": True},
    {"grup": "1", "kod": 8, "ad": "Ödeme Emri Tebliği", "uzun_ad": "İcra/Ödeme Emrinin Tebliğe Çıkartılması", "masraf": 0, "destek": False}]}
ODEME_KALEMLERI = {"zaman": "01.12.2026 23:12", "kalemler": [
    {"kayit": 11, "aciklama": "LİSTE BORÇLUSU İKİ", "tutar": 100.5, "tarih": 1764590000000, "kalemler": [{"ad": "Tebligat Gideri", "adet": 1, "miktar": 100.5, "tur": "Masraf"}]},
    {"kayit": 12, "aciklama": "LİSTE BORÇLUSU İKİ", "tutar": 20, "tarih": None, "kalemler": []}]}
BANKA_SON = {"id": 7, "zaman": "28.11.2026 09:30", "durum": "var", "hata": "", "kalan_once": 5, "kalan_sonra": 4, "bugun": False, "bankalar": [
    {"ad": "T.C. ZİRAAT BANKASI A.Ş.", "eft": 10, "uyap_adi": "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ", "rehber": "", "uyap_id": None, "anahtar": "ziraat", "program": None},
    {"ad": "AKBANK T.A.Ş.", "eft": 46, "uyap_adi": "AKBANK T.A.Ş.", "rehber": "otomatik", "uyap_id": 777, "anahtar": "akbank", "program": {"gun": "2026-11-29", "sonuc": "gonderildi"}},
    {"ad": "BANKA A.Ş.", "eft": None, "uyap_adi": "", "rehber": "", "uyap_id": None, "anahtar": "", "program": None}]}
# Safahat (01.12.2026): "Safahatı UYAP'tan al" işi bitince dosya_mali yanıtında görünür.
SAFAHAT_VERI = [{"birim": "Manisa 2. İcra Dairesi", "gun": "12.11.2026 14:05", "sira": "2026-11-12 14:05", "tur": "Haciz Talebi",
                 "aciklama": "Banka haczi talebi kabul edildi.", "statu": "Tamamlandı", "personel": ""},
                {"birim": "Manisa 2. İcra Dairesi", "gun": "01.10.2026 00:00", "sira": "2026-10-01 00:00", "tur": "Takip Açılışı",
                 "aciklama": "", "statu": "", "personel": ""}]
MALI_VERI = {
    "alim": {"hesap": "30.11.2026 21:10", "tahsilat": "30.11.2026 21:10",
             "toplamlar": {"toplamTahsilat": 1500, "toplamreddiyat": 300, "haricen": 0, "toplamKalan": 1200, "isIcraMi": True}},
    "hesap": [{"grup": 1, "ad": "Takipte Kesinlesen Miktar", "tutar": 12500.5}, {"grup": 1, "ad": "Basvurma Harci", "tutar": None},
              {"grup": 2, "ad": "Yatan Para", "tutar": 1500}, {"grup": 3, "ad": "Bakiye Borç Miktari", "tutar": 11800.75}],
    "tahsilat": [
        {"tur": "tahsilat", "sinif": "borc", "kayit": 1, "makbuz": "M1", "birim": "", "odeyen": "ÖDEYEN A", "tahsilat_turu": "Haricen Tahsilat",
         "gun": "20.11.2026 10:00", "sira": "2026-11-20 10:00", "tutar": 1000, "hesaplama": 0, "kalan": 950, "tahsil_harci": 22.75, "dosya_no": ""},
        {"tur": "tahsilat", "sinif": "borc", "kayit": 2, "makbuz": "M2", "birim": "", "odeyen": "ÖDEYEN B", "tahsilat_turu": "Maaş Kesintisi",
         "gun": "05.10.2026 09:00", "sira": "2026-10-05 09:00", "tutar": 500, "hesaplama": 0, "kalan": 500, "tahsil_harci": None, "dosya_no": ""},
        {"tur": "harc", "sinif": "masraf", "kayit": 3, "makbuz": "M3", "birim": "", "odeyen": "VEKİL", "tahsilat_turu": "Başvurma Harcı",
         "gun": "01.09.2026 11:00", "sira": "2026-09-01 11:00", "tutar": 427.6, "hesaplama": 0, "kalan": 0, "tahsil_harci": None, "dosya_no": ""}],
    "reddiyat": [{"makbuz": "R1", "durum": "Ödemesi Yapıldı", "miktar": 300, "birim": "", "kisi": "VEKİL", "neden": "Alacaklıya Ödeme",
                  "gun": "25.11.2026 14:00", "sira": "2026-11-25 14:00", "gelir_vergisi": 0, "damga_vergisi": 0, "odenecek": 300}]}
TARAMA = {"hal": None, "yoklama": 0}
# Dosya penceresi: SGK sorgusunun ayrıntısı (sorgu_sgk.rs `sgk_sonuclari` biçimi).
SGK_SON = {"id": 2, "zaman": "26.11.2026 09:00", "durum": "var", "hata": "", "bugun": False, "altlar": [
    {"alt": "ssk_calisan", "ad": "SSK Çalışanı", "durum": "var", "mesaj": "", "sorgu_tarihi": "26.11.2026", "kayitlar": [
        {"kapsam": "4A", "sicil": "S1", "ilk_giris": "01.02.2020", "isyeri": "ÖRNEK GIDA LTD.", "adres": "Konak İzmir", "isyeri_sicil": "123", "vergi": "1234567890",
         "donem": "2026/10", "son_giris": "01.03.2024", "cikis": None, "araci": "Alt İşveren", "asil_isveren": "ASIL SANAYİ A.Ş.", "asil_vergi": "999",
         "kurum": "", "kurum_il": "", "kurum_ilce": "", "unvan": "", "durum_kapsami": "", "durum_aciklamasi": "", "isveren_kimlik": "",
         "asil_adres": "Yunusemre Manisa", "asil_sicil": "77"}]},
    {"alt": "ssk_emekli", "ad": "SSK Emeklisi", "durum": "yok", "mesaj": "Borçlunun 4/A kapsamında emekli kaydı bulunmamaktadır.", "sorgu_tarihi": "", "kayitlar": []},
    {"alt": "isyeri", "ad": "İş yeri", "durum": "var", "mesaj": "", "sorgu_tarihi": "", "kayitlar": [
        {"sira_no": "5", "unvan": "BORÇLU İŞ YERİ", "il": "35", "mahiyet": "Lokanta", "adres": "Bornova", "eski_sube": "1", "yeni_sube": "2",
         "yoneticiler": [{"ad": "AHMET YÖNETİCİ", "gorev": "İŞVEREN", "tckn": "111", "uyruk": "TC", "baba": "", "ana": "", "cinsiyet": "", "dogum_tarihi": "01.01.1980",
                          "dogum_yeri": "İzmir", "referans": ""}]}],
     "yetkililer": [{"ad": "MEHMET YETKİLİ", "gorev": "YETKİLİ", "tckn": "222", "uyruk": "TC", "baba": "ALİ", "ana": "AYŞE", "cinsiyet": "Erkek",
                     "dogum_tarihi": "02.02.1975", "dogum_yeri": "Ankara", "referans": "R1"}]}]}
# Dosya penceresi 3. aşama: iletişim notları (ekleme ve okuma; silme / düzeltme yok).
NOTLAR = {"liste": [], "postlar": [], "okuma": 0}
# Dosya penceresi 4. aşama: İş Listesi uçları (/__cu__/veri/is/…; is_api.rs biçimi). EK: sonradan eklenen borçlu (kesinleşme adımları).
EK = {"borclu": False}
PDF_MODELLER = []
# Maaş haczi (maas_haczi.rs biçimi): dosya 2'nin borçlusunun güncel işvereni (maaş haczi gitmemiş) ve eski işvereni (gitmiş).
TALEP_OZEL = "ÖRNEK GIDA LTD. ŞTİ. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:Konak İzmir) haciz konulmasını"
MAAS = {"borclular": [{"bag": 201, "ad": "LİSTE BORÇLUSU İKİ", "isverenler": [
    {"unvan": "ÖRNEK GIDA LTD. ŞTİ.", "anahtar": "ornek gida", "kamu": False, "kapsam": "4A", "kimlik": "vkn", "program": None, "son_talep": None, "vergi": "1234567890", "sicil": "123", "adres": "Konak İzmir",
     "il": "", "ilce": "", "giris": "01.03.2024", "cikis": None, "donem": "2026/10", "guncel": True, "araci": "Alt İşveren", "asil_unvan": "ASIL SANAYİ A.Ş.",
     "asil_adres": "Yunusemre Manisa", "asil_sicil": "77", "asil_vergi": "999", "gorev": "", "son_gorulme": "26.11.2026", "durum": "gonderilmedi",
     "zincir": None, "tebligat": None, "talep_metni": TALEP_OZEL},
    {"unvan": "ESKİ İŞVEREN A.Ş.", "anahtar": "eski isveren", "kamu": False, "kapsam": "4A", "kimlik": "", "program": None, "son_talep": "10.01.2026", "vergi": "", "sicil": "55", "adres": "Bornova İzmir",
     "il": "", "ilce": "", "giris": "01.01.2022", "cikis": None, "donem": "2025/12", "guncel": False, "araci": "", "asil_unvan": "", "asil_adres": "",
     "asil_sicil": "", "asil_vergi": "", "gorev": "", "son_gorulme": "01.02.2026", "durum": "gonderildi",
     "zincir": {"talep": "10.01.2026", "talep_iso": "2026-01-10", "karar": "kabul", "durum_kod": "cevap_bekleniyor", "kep": False, "tebligat_sayi": 1},
     "tebligat": {"muhatap": "ESKİ İŞVEREN A.Ş.", "gun": "12.01.2026", "sonuc": "edildi", "sonuc_gunu": "15.01.2026", "cevapli": True,
                  "e_tebligat": False, "asama": "edildi", "barkod": "4000000000002", "ptt": "TESLİM EDİLDİ", "ptt_gunu": "15.01.2026"},
     "talep_metni": "ESKİ İŞVEREN A.Ş. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:Bornova İzmir) haciz konulmasını"}]}],
    "maas_adimi": 1, "isvereni_bilinmeyen_adim": 0}


def sb(i, anahtar, baslik, kontrol="", sonraki=None, etiketler=None, sure="2 iş günü sonra"):
    return {"id": i, "anahtar": anahtar, "baslik": baslik, "aciklama": "", "kontrol": kontrol, "aktif": True, "hazir": True, "etiketler": etiketler or [],
            "sure_metni": sure, "sonraki": sonraki or {}}


IS_BEN = {"ben": {"id": 1, "hesap": "ayse", "ad": "Ayşe Avukat", "yonetici": True}, "bugun": "2026-11-30",
          "kisiler": [{"id": 1, "hesap": "ayse", "ad": "Ayşe Avukat", "rol": "yonetici"}, {"id": 2, "hesap": "mehmet", "ad": "Mehmet Katip", "rol": "uye"}],
          "etiketler": [{"id": 10, "anahtar": "is-kesinlestirme", "ad": "Takip Kesinleştirme"}, {"id": 11, "anahtar": "is-odeme-sozu", "ad": "Ödeme Sözü"},
                        {"id": 12, "anahtar": "e-haciz", "ad": "Haciz"}, {"id": 13, "anahtar": "e-icra", "ad": "İcra"}],
          "sablonlar": [sb(1, "h-odeme-emri", "Tebligat oluşturuldu kontrol", etiketler=[10]), sb(2, "h-ptt-teslim", "PTT'ye verildi kontrol", etiketler=[10]),
                        sb(3, "h-teblig-durum", "Tebliğ kontrol", etiketler=[10]), sb(4, "h-mazbata", "Mazbata dönüşü kontrol", etiketler=[10]),
                        sb(5, "h-kes-tarih", "Kesinleşme tarihi kontrol", "Kesinleşme günü geldi ve süresinde itiraz edilmedi mi?",
                           {"olumlu": {"sonraki_sablon_id": 6, "ad": "İtiraz yok"}, "olumsuz": {"sonraki_sablon_id": None, "ad": "İtiraz var"}}, [10]),
                        sb(6, "h-kes-gonder", "Kesinleştirme talebi gönder", etiketler=[10]),
                        sb(20, "h-hz-talep", "Haciz talep et", "Haciz talebi gönderildi mi?", etiketler=[12]), sb(21, "h-hz-tensip", "Tensip kontrol", etiketler=[12]),
                        sb(22, "h-hz-teb-olustu", "Haciz tebligatı oluşturuldu kontrol", etiketler=[12]), sb(23, "h-hz-ptt", "Haciz tebligatı PTT'ye verildi kontrol", etiketler=[12]),
                        sb(24, "h-hz-teblig", "Haciz tebliğ kontrol", etiketler=[12]), sb(25, "h-odeme-sozu", "Ödeme sözü takibi", etiketler=[11])]}


def gorev(i, baslik, **k):
    g = {"id": i, "ust_gorev_id": None, "baslik": baslik, "aciklama": "", "durum": "acik", "onay_gerekir": False, "sorumlu_id": 1, "sorumlu_adi": "Ayşe Avukat",
         "olusturan_id": 1, "son_tarih": "2026-12-03", "sonuc": "", "sonuc_notu": "", "dosya_id": 2, "taraf_id": None, "taraf_adi": "", "sablon_id": None,
         "konu": "", "etiketler": [], "erteleme_bekliyor": False, "gecikti": False, "gecikme_gun": 0, "tamamlanma": None, "olusturulma": "2026-11-20 09:00"}
    g.update(k)
    return g


ISLER = {"liste": [gorev(1, "LİSTE BORÇLUSU İKİ – Takyidat kontrol", sorumlu_id=2, sorumlu_adi="Mehmet Katip", son_tarih="2026-11-25", gecikti=True, gecikme_gun=5,
                         olusturulma="2026-11-24 10:00"),
                   gorev(2, "Müvekkile bildirim", durum="tamamlandi", sonuc="olumlu", sonuc_notu="Bilgi verildi", tamamlanma="2026-11-20 10:00", son_tarih="2026-11-20")],
         "sorgular": [], "postlar": []}


def is_karsila(uc, q, g):
    if uc == "is/ben":
        return IS_BEN
    if uc == "is/liste":
        ISLER["sorgular"].append(q)
        return ISLER["liste"]
    ISLER["postlar"].append((uc, g))
    if uc == "is/ac":
        i = 100 + len(ISLER["liste"])
        kisi = next((k["ad"] for k in IS_BEN["kisiler"] if k["id"] == g.get("sorumlu_id")), None)
        ISLER["liste"].append(gorev(i, g["baslik"], konu=g.get("konu", ""), taraf_id=g.get("taraf_id"), taraf_adi=g.get("taraf_adi", ""),
                                    sablon_id=g.get("sablon_id"), sorumlu_id=g.get("sorumlu_id"), sorumlu_adi=kisi, son_tarih=g.get("son_tarih") or "2026-12-03",
                                    olusturulma="2026-11-30 12:%02d" % (i % 60)))
        return {"id": i}
    if uc == "is/durum":
        t = next(x for x in ISLER["liste"] if x["id"] == g["id"])
        t["durum"] = "tamamlandi" if g["durum"] == "tamamla" else g["durum"]
        t["sonuc"] = g.get("sonuc", "")
        oneri = None
        if t["sablon_id"] == 5 and g.get("sonuc") == "olumlu":
            oneri = {"sablon_id": 6, "baslik": "Kesinleştirme talebi gönder", "sonuc_adi": "İtiraz yok", "son_tarih": "2026-12-11", "sure_metni": "0 iş günü sonra",
                     "onay_gerekir": False, "sorumlu_id": 1}
        return {"durum": t["durum"], "oneri": oneri}
    if uc == "is/oneriden_ac":
        o = next(x for x in ISLER["liste"] if x["id"] == g["onceki"])
        i = 100 + len(ISLER["liste"])
        ISLER["liste"].append(gorev(i, o["taraf_adi"] + " – Kesinleştirme talebi gönder", konu=o["konu"], taraf_id=o["taraf_id"], taraf_adi=o["taraf_adi"],
                                    sablon_id=g["sablon_id"], son_tarih=g["son_tarih"]))
        return {"id": i}
    if uc == "is/ertele":
        t = next(x for x in ISLER["liste"] if x["id"] == g["id"])
        t["son_tarih"], t["gecikti"], t["gecikme_gun"] = g["yeni_tarih"], False, 0
        return {"uygulandi": True}
    if uc == "is/not":
        return {"id": 1}
    return None


def uyar(suzgec, deger):
    """Kodlu süzgeç: boş = hepsi; "!a\\nb" = hariç; yoksa seçilenlerden biri."""
    if not suzgec:
        return True
    if suzgec.startswith("!"):
        return deger not in suzgec[1:].split("\n")
    return deger in suzgec.split("\n")


def suzulen(q):
    bek, var = q.get("gorunum") == "bekleyen", q.get("gorunum") == "varlik"
    hepsi = BEKLEYEN if bek else VARLIK if var else TUMU
    rs = [s for s in hepsi if uyar(q.get("grup"), s["grup"]) and uyar(q.get("tg"), s["tg"]) and (bek or var or uyar(q.get("talep"), s["_karar"]))]
    if q.get("sirala") == "son_gun":
        rs = sorted(rs, key=lambda s: (s["alan"][5]["m"] == "", s["alan"][5]["m"][6:] + s["alan"][5]["m"][3:5] + s["alan"][5]["m"][:2]), reverse=q.get("yon") == "azalan")
    return hepsi, rs


def secenek(cift, etiketler=None):
    return [{"deger": d, "etiket": (etiketler or {}).get(d, d), "adet": n} for d, n in cift]


def liste_yaniti(q):
    bek, var = q.get("gorunum") == "bekleyen", q.get("gorunum") == "varlik"
    hepsi, rs = suzulen(q)
    gruplar = BEK_GRUPLAR if bek else VAR_GRUPLAR if var else GRUPLAR
    say = lambda alan: [(k, sum(1 for s in hepsi if s[alan] == k)) for k in sorted({s[alan] for s in hepsi})]
    sec = {"grup": secenek(say("grup"), {k: e for k, e, _ in gruplar}), "tg": secenek(say("tg"), dict(TURLER)), "kume": secenek([("genel", len(hepsi))], dict(KUMELER)),
           "tur": secenek(say("tur"), {"arac": "Araç", "tasinmaz": "Taşınmaz", "banka": "Banka", "maas": "Maaş", "genel": "Genel talep"}),
           "talep": secenek(say("_karar"), {"kabul": "Kabul", "ret": "Ret", "bekleniyor": "Karar bekleniyor", "eski": "Eski tür talep", "yok": "(talep yok)"}),
           "beklenen": secenek([("cevap", 2), ("karar", 1), ("dusme", 1)], {"cevap": "Cevap", "karar": "Karar (tensip)", "dusme": "Haczin düşmesi"}),
           "birim": secenek([(b, 1) for b in sorted({s["birim"] for s in hepsi})]), "dosya_no": [], "alacakli": [], "borclu": [], "yil": [], "acilis_yil": [], "acilis_ay": []}
    for c in (BEK_SUTUN if bek else VAR_SUTUN if var else TUMU_SUTUN):
        sec.setdefault(c["k"], [])
    return {"gorunum": "bekleyen" if bek else "varlik" if var else "tumu", "toplam": len(rs), "dosya_sayisi": len({s["dosya"] for s in rs}), "sayfa": 1, "boyut": 100,
            "satirlar": [{k: v for k, v in s.items() if not k.startswith("_")} for s in rs], "secenekler": sec, "secenek_siniri": 300, "genel_toplam": len(hepsi),
            "sutunlar": BEK_SUTUN if bek else VAR_SUTUN if var else TUMU_SUTUN,
            "duzen": (["birim", "dosya_no", "borclu", "tur", "beklenen", "kalan", "son", "konu", "baslangic", "kontrol", "grup", "alacakli"] if bek
                      else VAR_DUZEN if var else ["birim", "dosya_no", "borclu", "tur", "konu", "islem", "sonuc", "grup", "son_gun", "talep", "alacakli"]),
            "gruplar": [{"kod": k, "etiket": e, "ton": t} for k, e, t in gruplar],
            "turler": [{"kod": k, "etiket": e} for k, e in TURLER], "kumeler": [{"kod": k, "etiket": e} for k, e in KUMELER],
            "gorunumler": [{"kod": "bekleyen", "etiket": "Bekleyen süreler", "adet": 3}, {"kod": "varlik", "etiket": "Haciz konabilir", "adet": 3},
                           {"kod": "tumu", "etiket": "Tümü", "adet": len(TUMU)}],
            "rol_disi": 29, "uzere_gun": 60, "eski_gun": 60, "bugun": "2026-11-29"}


def tarama_sozlugu(durum):
    t = {"id": "t1", "durum": durum, "mod": "haciz", "asama": "tebligat" if durum == "calisiyor" else "bitti", "kapsam": "Süzgeçteki 2 dosya",
         "mesaj": "Evrak listeleri alınıyor", "i": 1, "toplam": 2, "kalan_sn": 12, "aralik_sn": 3.0, "mola_kalan_sn": None, "alinan": 2, "yeni_dosya": 0,
         "taraf_cekilen": 0, "kapandi": 0, "takip_okunan": 0, "takip_okunamayan": 0, "uyari_sayisi": 0, "uyarilar": [], "rapor": [], "captcha": None}
    if durum == "bitti":
        t.update({"mesaj": "Tamamlandı: 2 dosyanın haciz durumu alındı.", "i": 2, "kalan_sn": None, "rapor": ["✔ 2 dosyanın evrak listesi alındı; 3 belge okundu."]})
    return t


def tarama_karsila(route):
    r = route.request
    if "/icra_guncelle/dosya" in r.url:
        # Tek dosya işi: başlat → bir yoklamada bitti; bitince hesap / tahsilat kayıtlı olur.
        if r.method == "POST":
            DOSYA_ISI["govdeler"].append(json.loads(r.post_data or "{}"))
            DOSYA_ISI["yoklama"] = 0
            t = {"id": "d1", "durum": "calisiyor", "dosya": 2, "mesaj": "Dosya hesabı alınıyor…", "rapor": [], "uyarilar": [], "uyari_sayisi": 0}
        else:
            DOSYA_ISI["yoklama"] += 1
            son = DOSYA_ISI["govdeler"][-1] if DOSYA_ISI["govdeler"] else {}
            if son.get("safahat"):
                MALI["safahat"] = True
            elif not any(son.get(a) for a in ("talep_turleri", "odeme_listesi", "talep", "odeme", "banka_haczi", "belge")):
                MALI["alindi"] = True
            t = {"id": "d1", "durum": "bitti", "dosya": 2, "mesaj": "2024/2210: dosya hesabı ve tahsilatlar UYAP'tan alındı.", "mali_alindi": True,
                 "rapor": ["✔ Dosya hesabı alındı (4 kalem)."], "uyarilar": [], "uyari_sayisi": 0}
            # Talep türleri / mahkeme ödeme kalemleri (01.12.2026, talep_gonder.rs biçimi).
            if son.get("talep_turleri"):
                t.update(mali_alindi=False, mesaj="2024/2210: 5 talep türü UYAP'tan alındı.", talep_turleri=TALEP_TURLERI)
            if son.get("odeme_listesi"):
                t.update(mali_alindi=False, mesaj="2024/2210: mahkemenin kaydettiği 2 ödeme kalemi.", odeme_kalemleri=ODEME_KALEMLERI)
            if son.get("belge", {}).get("liste"):
                t.update(mali_alindi=False, mesaj="2024/2210: evrak listesi UYAP'tan alındı (2 evrak).",
                         belge_sonuc={"durum": "liste", "sayi": 2, "mesaj": "2024/2210: evrak listesi UYAP'tan alındı (2 evrak)."})
            elif son.get("belge"):
                BELGE["tensip"] = True
                t.update(mali_alindi=False, mesaj="2024/2210: Tensip zaptı (evrak 11) UYAP'tan alındı.",
                         belge_sonuc={"durum": "var", "no": 11, "talep": 10, "mesaj": "2024/2210: Tensip zaptı (evrak 11) UYAP'tan alındı."})
        route.fulfill(status=200, content_type="application/json", body=json.dumps({"tarama": t}))
        return
    if r.method == "POST":
        g = json.loads(r.post_data or "{}")
        if r.url.rstrip("/").endswith("/icra_guncelle"):
            TARAMALAR.append(g)
            TARAMA["hal"], TARAMA["yoklama"] = "calisiyor", 0
        veri = {"tarama": tarama_sozlugu(TARAMA["hal"] or "bitti")}
    else:
        if TARAMA["hal"] == "calisiyor":
            TARAMA["yoklama"] += 1
            if TARAMA["yoklama"] >= 2:
                TARAMA["hal"] = "bitti"
        veri = {"tarama": tarama_sozlugu(TARAMA["hal"]) if TARAMA["hal"] else None}
    route.fulfill(status=200, content_type="application/json", body=json.dumps(veri))


def karsila(route):
    u = urllib.parse.urlparse(route.request.url)
    uc = u.path.split("/__cu__/veri/")[1]
    q = dict(urllib.parse.parse_qsl(u.query, keep_blank_values=True))
    g = json.loads(route.request.post_data or "{}") if route.request.method == "POST" else None
    if uc == "dosya_pdf":
        PDF_MODELLER.append(g)
        route.fulfill(status=200, content_type="application/pdf", body=b"%PDF-1.4 sahte")
        return
    if g is not None:
        POSTLAR.append((uc, g))
    if uc.startswith("is/"):
        veri = is_karsila(uc, q, g)
    elif uc == "is_belgesi":
        BELGE_SORGULARI.append(q)
        if q.get("evrak"):
            veri = {"hedef": "evrak", "no": int(q["evrak"]), "talep": None, "belge": TENSIP_BELGE if q["evrak"] == "11" else TALEP_BELGE}
        elif q.get("tensip") != "1":
            veri = {"hedef": "evrak", "no": 10, "talep": 10, "belge": TALEP_BELGE}
        elif BELGE["tensip"]:
            veri = {"hedef": "evrak", "no": 11, "talep": 10, "belge": TENSIP_BELGE}
        else:
            veri = {"hedef": "tensip_yok", "talep": 10}
    elif uc == "evrak_listesi":
        BELGE["liste_sorgu"] += 1
        veri = EVRAK_LISTESI
    elif uc == "evrak_belge":
        veri = TENSIP_BELGE if q.get("no") == "11" else TALEP_BELGE
    elif uc == "evrak_belge_pdf":
        import base64
        veri = {"pdf": base64.b64encode(b"%PDF-1.4\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF").decode()}
    elif uc == "haciz_listesi":
        LISTE_SORGULARI.append(q)
        veri = liste_yaniti(q)
    elif uc == "haciz_dosya_kimlikleri":
        KIMLIK_SORGULARI.append(q)
        veri = []
        for s in suzulen(q)[1]:
            if s["dosya"] not in veri:
                veri.append(s["dosya"])
    elif uc == "haciz_istek":
        TAHMINLER.append(g)
        n = len(g.get("dosyalar") or [])
        veri = {"secilen": n, "dosya": n, "islenecek": n, "denetlenebilir": 0, "denetlenecek": 0, "kesinlesme_secili": bool(g.get("kesinlesme", True)),
                "kapsam_disi": {"toplam": 0, "kesinlesmemis": 0, "durmus": 0, "diger": 0}, "atlanan": 0, "kapali": 0, "bulma": n, "liste_ile": False,
                "ptt": 1, "ptt_sure_sn": 10, "listeli": n, "listesiz": 0, "banka_cevabi": 2, "banka_cevabi_secili": bool(g.get("banka_cevabi")),
                "konu": 0, "konu_secili": bool(g.get("konu")), "hazirlik": 1, "belge": 3, "istek": 2 * n + 4, "sure_sn": (2 * n + 4) * 3,
                "turler": [{"tur": "talep", "ad": "haciz talebi", "adet": 1}, {"tur": "mahrumiyet", "ad": "taşıt mahrumiyet evrakı", "adet": 2}]}
    elif uc == "dosyalar":
        veri = {"toplam": 0, "sayfa": 1, "boyut": 100, "satirlar": [], "secenek_siniri": 300, "avukat_bilinmiyor": False, "genel_toplam": 0, "secenekler": {}}
    elif uc == "dosya":
        DOSYA_ISTEKLERI.append(q.get("id"))
        i = int(q.get("id", "1"))
        veri = {"kunye": {"id": i, "dosya_no": DOSYALAR[i][1], "birim": DOSYALAR[i][0], "tur": "İcra Dosyası", "acik": True, "durum": "Açık",
                          "islem_durumu_etiket": "Açık", "acilis_tarihi": "2025-03-10", "uyap": {}, "talimat": False},
                "takip": {}, "taraflar": [], "tebligatlar": [], "alinamayan": []}
        if i == 2:
            veri["takip"] = {"okundu": True, "turu": "1", "yolu": "2", "sekli": "3", "turu_ad": "İlamsız Takip", "yolu_ad": "Genel Haciz Yolu",
                             "sekli_ad": "Örnek 7 ödeme emri", "ornek_no": "7", "alacak_toplam": "12500.5", "vekalet_ucreti": "2000", "tahsil_harci": "570.25",
                             "kesinlesme_suresi_gun": 7, "kural": "İlamsız", "itiraz_gun": 7, "itiraz_durdurur": True, "dayanak": ""}
            veri["kunye"].update({"islem_durumu": "aktif", "islem_durumu_etiket": "Aktif", "son_guncelleme": "28.11.2026 14:05", "yargi_turu": "İcra"})
            veri["taraflar"] = [
                {"bag": 200, "rol": "alacakli", "rol_etiket": "Alacaklı", "ad": "ÖRNEK BANKASI A.Ş.", "kimlik": "1234567890", "vekiller": "Av. Deneme Avukat"},
                {"bag": 201, "rol": "borclu", "rol_etiket": "Borçlu", "ad": "LİSTE BORÇLUSU İKİ", "asama": "kesinlesti", "asama_metni": "Kesinleşti (10.02.2025)",
                 "kesinlesme": "Kesinleşti", "kesinlesme_durumu": "kesinlesti", "tebligat": "Tebliğ edildi 03.02.2025", "kimlik": "11111111111", "vekiller": "",
                 "mernis": {"adres": "YENİ MAH. 5. SOK. NO 3 BORNOVA / İZMİR", "teblig_adresi": "ESKİ MAH. 1. SOK. NO 9 KONAK / İZMİR", "zaman": "12.10.2026 09:30", "etiket": "Adres değişmiş"}}]
            veri["tebligatlar"] = [{"id": 1, "evrak_no": 12, "tur": "Ödeme Emri", "muhatap": "LİSTE BORÇLUSU İKİ", "borclu": "LİSTE BORÇLUSU İKİ", "evrak_tarihi": "20.01.2025",
                                    "barkod": "RR123", "elektronik": False, "ptt_durumu": "Teslim edildi", "son_islem_tarihi": "03.02.2025", "mazbata": "", "teslim_sekli": ""}]
            if EK["borclu"]:
                veri["taraflar"].append({"bag": 202, "rol": "borclu", "rol_etiket": "Borçlu", "ad": "YENİ BORÇLU ÜÇ", "asama": "teblig", "asama_metni": "Tebliğ (26.11.2026)",
                                         "kesinlesme": "Kesinleşme bekliyor", "kesinlesme_durumu": "kesinlesme_bekliyor", "kesinlesme_tarihi": "2026-12-10",
                                         "tebligat": "Tebliğ edildi 26.11.2026", "kimlik": "22222222222", "vekiller": ""})
    elif uc == "haciz_dosya":
        # Dosya kartı: dosya 1'de üç adım (en yenisi üstte), dosya 3'te adım yok.
        KART_ISTEKLERI.append(q.get("dosya"))
        veri = {"zincirler": [], "kontrol": "28.11.2026", "bugun": "2026-11-29"}
        if q.get("dosya") == "1":
            veri["zincirler"] = [
                {"z": 13, "tur": "banka", "tur_adi": "Banka", "kaynak": "talepsiz", "grup": "islem", "grup_etiket": "Sonuç bekleniyor", "ton": "mor",
                 "konu": a("A BANKASI, B BANKASI +1"), "talep": a(), "islem": a("3 tebligat: 2 tebliğ, 1 iade", "", "kritik"), "sonuc": a("1/3 cevap", "", "bekle"),
                 "son_gun": a(), "bekleme": {"ad": "Cevap", "baslangic": "24.11.2026", "son": "04.12.2026", "kalan": "5 gün", "ton": "", "grup": "surede", "grup_etiket": "Süresi içinde"},
                 "gerekce": "", "konular": [], "kep": False,
                 "yazilar": [{"gun": "23.11.2026", "tur": "İcra Daireleri Haciz Tebliğ Yazısı", "kaldirma": False}],
                 "tebligatlar": [{"muhatap": "A BANKASI", "sonuc": "tebliğ edildi 24.11.2026", "ton": "iyi", "cevap": "26.11.2026: hesap var (1.250,50 TL)", "hesap": True},
                                 {"muhatap": "B BANKASI", "sonuc": "iade döndü 25.11.2026", "ton": "kritik", "cevap": "", "hesap": False},
                                 {"muhatap": "C BANKASI", "sonuc": "sonuç bekleniyor", "ton": "bekle", "cevap": "", "hesap": False}],
                 "cevaplar": []},
                {"z": 12, "tur": "tasinmaz", "tur_adi": "Taşınmaz", "kaynak": "portal", "grup": "uzere", "grup_etiket": "Düşmek üzere", "ton": "uyari",
                 "konu": a("İZMİR / BORNOVA / ERZENE / 1234/5"), "talep": a("03.01.2026 → Kabul", "", "iyi"), "islem": a("Şerh yazısı 03.01.2026", "", "iyi"),
                 "sonuc": a("Tapu: şerh işlendi 05.01.2026", "", "iyi"), "son_gun": a("05.01.2027", "38 gün kaldı", "uyari"),
                 "bekleme": {"ad": "Haczin düşmesi", "baslangic": "05.01.2026", "son": "05.01.2027", "kalan": "38 gün", "ton": "", "grup": "dusme", "grup_etiket": "Haciz düşmek üzere"},
                 "gerekce": "", "konular": ["İZMİR / BORNOVA / ERZENE / 1234/5"], "kep": False,
                 "yazilar": [{"gun": "03.01.2026", "tur": "Taşınmaz Şerh Ekleme Yazısı", "kaldirma": False}], "tebligatlar": [], "cevaplar": ["05.01.2026"]},
                {"z": 11, "tur": "arac", "tur_adi": "Araç", "kaynak": "talepsiz", "grup": "red", "grup_etiket": "Reddedildi", "ton": "kritik",
                 "konu": a("35 TST 001"), "talep": a("01.12.2025 → Ret 02.12.2025", "", "kritik"), "islem": a(), "sonuc": a("Ret gerekçesi: Araç üzerinde rehin", "", "kritik"),
                 "son_gun": a(), "bekleme": None, "gerekce": "Araç üzerinde rehin bulunduğundan talebin reddine", "konular": [], "kep": False,
                 "yazilar": [], "tebligatlar": [], "cevaplar": []},
                # Uzun tebligat listesi: sekiz muhatap; biri iade dönmüş (açık kalır), yedisinin cevabı gelmiş (katlanır).
                {"z": 10, "tur": "maas", "tur_adi": "Maaş", "kaynak": "talepsiz", "grup": "var", "grup_etiket": "Haciz uygulandı", "ton": "iyi",
                 "konu": a("İŞVEREN 1, İŞVEREN 2 +6"), "talep": a(), "islem": a("8 tebligat: 7 tebliğ, 1 iade", "", "kritik"), "sonuc": a("7/8 cevap", "", "bekle"),
                 "son_gun": a("süresiz"), "bekleme": None, "gerekce": "", "konular": [], "kep": False, "yazilar": [],
                 "tebligatlar": [{"muhatap": "İŞVEREN %d" % i, "sonuc": "tebliğ edildi 01.10.2026", "ton": "iyi", "cevap": "05.10.2026", "hesap": False} for i in range(1, 8)]
                                + [{"muhatap": "İŞVEREN 8", "sonuc": "iade döndü 03.10.2026", "ton": "kritik", "cevap": "", "hesap": False}],
                 "cevaplar": []}]
        elif q.get("dosya") == "2":
            # Bir araç: 2024 haczi yeniden konmuş (z 23, "Yenilendi"), 2026 haczi düşmek üzere (z 22); banka adımı araca bağlı değil.
            arac_z = lambda z, grup, etiket, ton, gun: {
                "z": z, "tur": "arac", "tur_adi": "Araç", "kaynak": "talepsiz", "grup": grup, "grup_etiket": etiket, "ton": ton, "varliklar": [0],
                "konu": a("35 YNL 002"), "talep": a(), "islem": a("Mahrumiyet eklendi " + gun, "", "iyi"), "sonuc": a("Haciz uygulandı", "", "iyi"),
                "son_gun": a(), "bekleme": None, "gerekce": "", "konular": ["35 YNL 002"], "kep": False,
                "yazilar": [{"gun": gun, "tur": "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "kaldirma": False}], "tebligatlar": [], "cevaplar": []}
            veri["zincirler"] = [
                {"z": 21, "tur": "banka", "tur_adi": "Banka", "kaynak": "talepsiz", "grup": "red", "grup_etiket": "Reddedildi", "ton": "kritik", "varliklar": [],
                 "konu": a(), "talep": a("30.05.2026 → Ret 02.06.2026", "", "kritik"), "islem": a(), "sonuc": a("Ret gerekçesi: Borçlu hakkında tedbir kararı", "", "kritik"),
                 "son_gun": a(), "bekleme": None, "gerekce": "Borçlu hakkında tedbir kararı", "konular": [], "kep": False, "yazilar": [], "tebligatlar": [], "cevaplar": []},
                arac_z(22, "uzere", "Düşmek üzere", "uyari", "10.01.2026"),
                arac_z(23, "yenilendi", "Yenilendi", "notr", "01.03.2024")]
            veri["varliklar"] = [{
                "tur": "arac", "tur_adi": "Araç", "konu": "35YNL002", "bag": 201, "sorgu_gunu": "27.11.2026",
                "durum": {"grup": "uzere", "etiket": "Düşmek üzere", "metin": "Son gün 10.01.2027 (42 gün kaldı)", "ton": "uyari", "haciz": "10.01.2026"},
                "gecmis": [{"gun": "10.01.2026", "kaynak": "Sorguda haczimiz; haciz adımları evrakta", "durum": "Düşmek üzere", "metin": "Son gün 10.01.2027 (42 gün kaldı)",
                            "ton": "uyari", "ozet": "Mahrumiyet eklendi 10.01.2026 · Haciz uygulandı", "zincir": 22},
                           {"gun": "01.03.2024", "kaynak": "Sorguda haczimiz; haciz adımları evrakta", "durum": "Yenilendi", "metin": "10.01.2026 günü yeniden haciz konuldu",
                            "ton": "notr", "ozet": "Mahrumiyet eklendi 01.03.2024 · Haciz uygulandı", "zincir": 23}],
                "bilgi": ARAC_BILGISI}]
    elif uc == "maas_haczi":
        veri = MAAS if q.get("dosya") == "2" else {"borclular": [], "maas_adimi": 0, "isvereni_bilinmeyen_adim": 0}
    elif uc == "borclu_sorgulari":
        veri = {"dosya_islem_durumu": "aktif", "borclular": [], "turler": [],
                "sgk_altlari": [{"kod": "ssk_calisan", "ad": "SSK Çalışanı"}, {"kod": "isyeri", "ad": "İş yeri"}]}
        if q.get("dosya") == "2":
            veri["borclular"] = [{"bag": 201, "ad": "LİSTE BORÇLUSU İKİ", "islem_durumu": "aktif", "islem_notu": "", "bekleme_bitis": None, "uyap_kimligi": True,
                                  "kurum": False, "isverenler": [], "sirketler": [], "alacakli_dosyalar": [],
                                  "son": {"arac": {"id": 1, "zaman": "27.11.2026 10:00", "durum": "var", "hata": "", "kalan_once": 9, "kalan_sonra": 8, "bugun": False,
                                                   "araclar": [ARAC_BILGISI]}, "sgk": SGK_SON}}]
            if BANKA["v"]:
                veri["borclular"][0]["son"]["banka"] = BANKA_SON
    elif uc == "baglar":
        BAG_ISTEKLERI.append(q)
        veri = {"sayilar": {"bekliyor": 0, "gecerli": 1, "reddedildi": 0}, "satirlar": [
            {"id": 5, "tur": "talimat", "eslesme": "talimat", "durum": "onaylandi", "onaylayan": "", "onay_zamani": None,
             "ana": {"id": 2, "birim": "Manisa 2. İcra Dairesi", "dosya_no": "2024/2210", "acik": True, "tur": "İcra Dosyası"},
             "bagli": {"id": 9, "birim": "Uşak İcra Dairesi", "dosya_no": "2025/77", "acik": False, "tur": "Talimat Dosyası", "bizim_taraflar": [], "bizim_roller": [],
                       "satis_durumu": "", "satis_kanit": "", "satis_kanit_tarihi": None},
             "satisi_yapan": "", "borclu": "KAYA İNŞAAT LTD. ŞTİ.", "muvekkil": ""}]} if q.get("dosya") == "2" else {"sayilar": {}, "satirlar": []}
    elif uc == "iletisim_notlari":
        NOTLAR["okuma"] += 1
        veri = {"notlar": NOTLAR["liste"], "kullanicilar": [{"id": 1, "ad": "Ayşe Avukat"}, {"id": 2, "ad": "Mehmet Katip"}],
                "ben": {"id": 1, "ad": "Ayşe Avukat"}}
    elif uc == "iletisim_notu" and g is not None:
        NOTLAR["postlar"].append(g)
        if not str(g.get("metin", "")).strip():
            route.fulfill(status=400, content_type="application/json", body=json.dumps({"ok": False, "error": "Not boş olamaz."}))
            return
        z = g["zaman"]
        od = g.get("odeme")
        NOTLAR["liste"].insert(0, {"id": len(NOTLAR["liste"]) + 1, "zaman": z[8:10] + "." + z[5:7] + "." + z[0:4] + " " + z[11:16], "sira": z.replace("T", " "),
                                   "sekil": g["sekil"], "gorusulen": g["gorusulen"], "gorusen": g["gorusen"] or "Ayşe Avukat", "metin": g["metin"],
                                   "yazan": "Ayşe Avukat", "yazildi": "30.11.2026 12:00",
                                   "odeme": {"tarih": od["tarih"][8:10] + "." + od["tarih"][5:7] + "." + od["tarih"][0:4], "tutar": 5000.0, "gorev_id": 99, "durum": "acik", "sonuc": ""} if od else None,
                                   "is": None})
        veri = {"id": len(NOTLAR["liste"]), "odeme_gorev": 99 if od else None, "gorev": None}
    elif uc == "dosya_mali":
        MALI["istek"] += 1
        veri = dict(MALI_VERI) if MALI["alindi"] else {"alim": {"hesap": None, "tahsilat": None, "toplamlar": None}, "hesap": [], "tahsilat": [], "reddiyat": []}
        veri["alim"] = dict(veri["alim"], safahat="01.12.2026 22:40" if MALI["safahat"] else None)
        veri["safahat"] = SAFAHAT_VERI if MALI["safahat"] else []
    elif uc in ("gecmis", "listeler"):
        veri = []
    elif uc == "ozet":
        veri = {"borclu": 0, "acik_icra_dosya": 0, "icra_dosya": 0, "asamalar": [], "birimler": []}
    else:
        veri = None
    route.fulfill(status=200, content_type="application/json", body=json.dumps({"ok": True, "veri": veri}))


MOBIL_OLCUM = []
MOBIL_JS = """() => {
  const dp = document.getElementById('cu-dp'); const r = dp.getBoundingClientRect();
  const tasan = Array.from(dp.querySelectorAll('*')).filter(x => x.offsetParent !== null && x.getBoundingClientRect().right > innerWidth + 1)
    .slice(0, 12).map(x => x.tagName + '.' + x.className + ' ' + Math.round(x.getBoundingClientRect().width));
  const buyuk = Array.from(dp.querySelectorAll('button')).filter(b => b.offsetParent !== null && b.getBoundingClientRect().height > 60)
    .map(b => b.textContent.trim().slice(0, 30) + ' ' + Math.round(b.getBoundingClientRect().width) + 'x' + Math.round(b.getBoundingClientRect().height));
  return { dp: [Math.round(r.width), Math.round(r.height)], tasan: tasan, buyuk_dugme: buyuk, kaydirma: document.documentElement.scrollWidth - innerWidth };
}"""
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
    s = b.new_page(viewport={"width": 1700, "height": 900}, locale="tr-TR")
    hatalar = []
    s.on("pageerror", lambda x: hatalar.append(str(x)))
    s.route("**/__cu__/veri/**", karsila)
    s.route("**/__uyap_agent__/icra_guncelle**", tarama_karsila)

    def bekle(kosul, sure_ms=4000):
        for _ in range(sure_ms // 50):
            if kosul():
                return
            s.wait_for_timeout(50)
        raise AssertionError("koşul gerçekleşmedi")

    def govde_sayisi(n):
        s.wait_for_function("(n) => document.querySelectorAll('#cu-icra table.dl tbody.tik').length === n", arg=n)

    s.route("http://sahte.test/", lambda r: r.fulfill(status=200, content_type="text/html", body=SAYFA))
    s.goto("http://sahte.test/")
    s.add_style_tag(path=TEMA)
    s.add_script_tag(path=JS)
    s.evaluate("window.__cuIcraTakipAc()")
    s.wait_for_selector("#cu-icra .i-sekmeler button")
    sekmeler = s.eval_on_selector_all("#cu-icra .i-sekmeler button", "x => x.map(b => b.textContent.replace(/^[0-9]+/, '').replace(' ▾', ''))")
    assert sekmeler.index("Haciz") == sekmeler.index("Sorgu") + 1, sekmeler
    s.click("#cu-icra .i-sekmeler button:has-text('Haciz')")
    s.wait_for_selector("#cu-icra table.hz tbody.tik")

    # 1) Açılış: "Bekleyen süreler", eski bekleyişler hariç (üç satır); görünüm düğmeleri, beş kart, on iki başlık + seçim sütunu.
    #    Sütun sırası sunucunun düzenidir: beklenen ve kalan gün solda, Alacaklı sonda.
    assert LISTE_SORGULARI[-1].get("gorunum") == "bekleyen" and LISTE_SORGULARI[-1].get("grup") == "!eski", LISTE_SORGULARI[-1]
    govde_sayisi(2)   # art arda gelen aynı dosyanın satırları tek gruptur: Denizli (1 satır), İzmir (2 satır)
    assert s.locator("#cu-icra table.hz tbody.tik tr").count() == 3
    gorunumler = s.eval_on_selector_all("#cu-icra .sg-alt button", "x => x.map(b => [b.getAttribute('data-gorunum'), b.getAttribute('aria-selected'), b.textContent])")
    assert gorunumler == [["bekleyen", "true", "Bekleyen süreler3"], ["varlik", "false", "Haciz konabilir3"], ["tumu", "false", "Tümü6"]], gorunumler
    kartlar = s.eval_on_selector_all("#cu-icra .i-asama", "x => x.map(b => [b.getAttribute('data-grup'), b.querySelector('.n').textContent, b.getAttribute('aria-pressed')])")
    assert kartlar == [["gecikti", "1", "false"], ["surede", "1", "false"], ["dusme", "1", "false"], ["belirsiz", "0", "false"], ["eski", "1", "false"]], kartlar
    basliklar = s.eval_on_selector_all("#cu-icra table.hz thead button", "x => x.map(b => b.querySelector('span').textContent)")
    assert basliklar == ["İcra Dairesi", "Dosya No", "Borçlu", "Tür", "Beklenen", "Kalan", "Son gün", "Konu", "Başlangıç", "Son kontrol", "Durum", "Alacaklı"], basliklar
    assert s.locator("#cu-icra table.hz thead th.sec").count() == 1
    ilk = s.eval_on_selector("#cu-icra table.hz tbody.tik tr", "tr => Object.fromEntries(Array.from(tr.children).map(td => [td.getAttribute('data-s'), td.textContent]))")
    assert (ilk["birim"], ilk["dosya_no"], ilk["beklenen"], ilk["kalan"], ilk["grup"]) == ("Denizli İcra Dairesi", "2025/9009", "Karar (tensip)", "4 gün geçti", "Süresi geçti"), ilk
    assert s.eval_on_selector("#cu-icra table.hz tbody.tik tr td[data-s='kalan'] .hz-adim", "x => x.className") == "hz-adim kritik"
    assert "--cu-d-kritik" in s.eval_on_selector("#cu-icra table.hz tbody.tik tr td.sec", "td => td.getAttribute('style')"), "satır başındaki şerit durum rengindedir"
    assert s.locator("#cu-icra .i-dl-secili .et").count() == 1 and "Eski kayıt" in s.inner_text("#cu-icra .i-dl-secili"), "açılış süzgeci etiket olarak görünür"
    assert s.inner_text("#cu-icra .hz-secim .i-dl-sayi") == "3 satır · 2 dosya"
    not_ = s.eval_on_selector("#cu-icra .hz-not", "x => [x.textContent, x.title]")
    assert "UYAP'a istek atmaz" in not_[0] and "29 kayıt" in not_[1], not_
    assert s.locator("#cu-icra .i-arac .sg-alt button").count() == 3, "görünüm düğmeleri araç satırında"
    s.screenshot(path=os.path.join(CIKTI, "hz1_bekleyen.png"))
    # "Eski bekleyiş" kartı yalnız eskileri gösterir; karttan çıkınca açılış süzgecine dönülür.
    s.click("#cu-icra .i-asama[data-grup='eski']")
    govde_sayisi(1)
    assert LISTE_SORGULARI[-1].get("grup") == "eski"
    assert s.get_attribute("#cu-icra .i-asama[data-grup='eski']", "aria-pressed") == "true"
    s.click("#cu-icra .i-asama.on")
    govde_sayisi(2)
    assert LISTE_SORGULARI[-1].get("grup") == "!eski", LISTE_SORGULARI[-1]
    # "Süzgeçleri kaldır" eski bekleyişleri de getirir.
    s.click("#cu-icra .i-dahasi:has-text('Süzgeçleri kaldır')")
    govde_sayisi(3)
    assert not LISTE_SORGULARI[-1].get("grup") and s.locator("#cu-icra table.hz tbody.tik tr").count() == 4

    # 2) "Tümü": altı satır, üç dosya grubu, dokuz kart; adım tonları; itirazlı dosyada "istek atılmaz" işareti.
    s.click("#cu-icra .sg-alt button[data-gorunum='tumu']")
    govde_sayisi(3)
    assert LISTE_SORGULARI[-1].get("gorunum") == "tumu" and not LISTE_SORGULARI[-1].get("grup"), LISTE_SORGULARI[-1]
    assert s.locator("#cu-icra table.hz tbody.tik tr").count() == 6
    assert s.locator("#cu-icra .i-asama").count() == 9
    basliklar = s.eval_on_selector_all("#cu-icra table.hz thead button", "x => x.map(b => b.querySelector('span').textContent)")
    assert basliklar == ["İcra Dairesi", "Dosya No", "Borçlu", "Tür", "Konu", "İşlem", "Sonuç", "Durum", "Son gün", "Talep / karar", "Alacaklı"], basliklar
    assert s.locator("#cu-icra .i-dl-secili").count() == 0, "süzgeç yokken süzgeç satırı yer kaplamaz"
    assert s.locator("#cu-icra table.hz input.i-dosya-sec").count() == 3, "seçim kutusu dosya grubunun ilk satırında"
    assert s.locator("#cu-icra table.hz tbody.tik:nth-of-type(1) tr.ek td.tekrar").count() >= 2, "yinelenen dosya hücreleri soluk"
    tonlar = s.eval_on_selector_all("#cu-icra table.hz .hz-adim", "x => Array.from(new Set(x.map(e => e.className.split(' ').pop()))).sort()")
    assert tonlar == ["bekle", "iyi", "kritik", "uyari"], tonlar
    istek = s.eval_on_selector_all("#cu-icra table.hz .hz-istek", "x => x.map(e => [e.textContent, e.title, e.closest('tr').querySelector('.dno').textContent])")
    assert len(istek) == 1 and istek[0][0] == "istek atılmaz" and "itirazlı ya da durdurulmuş" in istek[0][1] and istek[0][2] == "2024/2210", istek
    borclu = s.eval_on_selector("#cu-icra table.hz tbody.tik:nth-of-type(2) td[data-s='borclu']", "td => [td.textContent, td.title]")
    assert borclu[0] == "KAYA İNŞAAT LTD. ŞTİ.+1" and "MEHMET KAYA" in borclu[1], borclu
    islem = s.eval_on_selector("#cu-icra table.hz tbody.tik:nth-of-type(1) tr:nth-child(3) td[data-s='islem']", "td => [td.textContent, td.title]")
    assert islem[0] == "3 tebligat: 2 tebliğ, 1 iade" and "B BANKASI: iade döndü" in islem[1], islem
    s.screenshot(path=os.path.join(CIKTI, "hz2_tumu.png"))
    # Kart ve tür düğmesi süzer.
    s.click("#cu-icra .i-asama[data-grup='uzere']")
    govde_sayisi(1)
    assert LISTE_SORGULARI[-1].get("grup") == "uzere"
    s.click("#cu-icra .i-asama.on")
    govde_sayisi(3)
    assert not LISTE_SORGULARI[-1].get("grup"), "Tümü görünümünde karttan çıkınca süzgeç kalkar"
    s.click("#cu-icra .sg-kume button[data-tg='banka']")
    govde_sayisi(2)
    assert LISTE_SORGULARI[-1].get("tg") == "banka" and s.get_attribute("#cu-icra .sg-kume button.on", "data-tg") == "banka"
    s.click("#cu-icra .sg-kume button[data-tg='tumu']")
    govde_sayisi(3)
    # Sütun başlığı süzgeci (Talep / karar → "Ret": listeden seçilir, talep gününe göre sıralanır) ve sıralama (Son gün).
    s.click("#cu-icra table.hz thead button[data-dl='talep']")
    s.wait_for_selector("#cu-icra .i-dlp")
    pencere = s.inner_text("#cu-icra .i-dlp")
    assert "Ret" in pencere and "Kabul" in pencere and "(talep yok)" in pencere and "Eskiden yeniye" in pencere, pencere
    s.screenshot(path=os.path.join(CIKTI, "hz3_karar_suzgeci.png"))
    s.click("#cu-icra .i-dlp label:has-text('Ret')")
    govde_sayisi(1)
    assert LISTE_SORGULARI[-1].get("talep") == "ret", LISTE_SORGULARI[-1]
    s.keyboard.press("Escape")
    s.click("#cu-icra .i-dahasi:has-text('Süzgeçleri kaldır')")
    govde_sayisi(3)
    s.click("#cu-icra table.hz thead button[data-dl='son_gun']")
    s.wait_for_selector("#cu-icra .i-dlp")
    s.click("#cu-icra .i-dlp .sirala button:has-text('Eskiden yeniye')")
    bekle(lambda: LISTE_SORGULARI[-1].get("sirala") == "son_gun" and LISTE_SORGULARI[-1].get("yon") == "artan")
    s.wait_for_function("() => document.querySelector('#cu-icra table.hz tbody.tik tr td[data-s=son_gun]').textContent === '05.01.2027'")
    # Penceredeki "Temizle" sıralamayı kaldırır.
    s.click("#cu-icra .i-dlp .alt-cubuk button:has-text('Temizle')")
    bekle(lambda: not LISTE_SORGULARI[-1].get("sirala"))
    s.click("#cu-icra .i-dlp .alt-cubuk button:has-text('Tamam')")
    govde_sayisi(3)

    # 3) "Haciz durumu…": seçim yokken süzgeçteki satırların dosyaları (bütün sayfalar); tahmin ve başlatma.
    s.click("#cu-icra .sg-kume button[data-tg='banka']")
    govde_sayisi(2)
    s.click("#cu-icra .i-is-grubu button[data-is='haciz']")
    s.wait_for_selector("#cu-icra .teb-plan")
    bekle(lambda: TAHMINLER)
    assert KIMLIK_SORGULARI[-1].get("gorunum") == "tumu" and KIMLIK_SORGULARI[-1].get("tg") == "banka" and "sayfa" not in KIMLIK_SORGULARI[-1], KIMLIK_SORGULARI[-1]
    assert TAHMINLER[-1]["dosyalar"] == [1, 2] and TAHMINLER[-1]["kesinlesme"] is True, TAHMINLER[-1]
    assert "süzgeçteki 2 dosya" in s.inner_text("#cu-icra .teb-plan")
    s.wait_for_selector("#cu-icra .teb-plan button:has-text('Başlat (2 dosya)')")
    s.screenshot(path=os.path.join(CIKTI, "hz4_plan.png"))
    # Süzgeç değişince kutu bayat kalmaz: kapanır.
    s.click("#cu-icra .sg-kume button[data-tg='tumu']")
    govde_sayisi(3)
    assert s.locator("#cu-icra .teb-plan").count() == 0, "kapsam değişince plan kutusu kapanır"
    # Seçim varsa yalnız seçili dosyalar: kimlik ucu çağrılmaz.
    kimlik_once = len(KIMLIK_SORGULARI)
    s.check("#cu-icra table.hz input.i-dosya-sec[data-dosya='3']")
    assert "1 dosya seçili" in s.inner_text("#cu-icra .i-secim")
    assert s.locator("#cu-icra .i-panel").count() == 0 and not DOSYA_ISTEKLERI, "seçim kutusu dosya kartını açmaz"
    s.click("#cu-icra .i-is-grubu button[data-is='haciz']")
    s.wait_for_selector("#cu-icra .teb-plan button:has-text('Başlat (1 dosya)')")
    assert "seçili 1 dosya" in s.inner_text("#cu-icra .teb-plan") and len(KIMLIK_SORGULARI) == kimlik_once and TAHMINLER[-1]["dosyalar"] == [3]
    # Seçim değişince açık kutu kapanır; "Süzgeçteki N dosyayı seç" bütün sayfaları seçer.
    s.click("#cu-icra .i-secim button:has-text('Süzgeçteki 3 dosyayı seç')")
    bekle(lambda: len(KIMLIK_SORGULARI) == kimlik_once + 1)
    s.wait_for_function("() => document.querySelector('#cu-icra .i-secim-sayi').textContent === '3 dosya seçili'")
    assert s.locator("#cu-icra .teb-plan").count() == 0
    assert s.locator("#cu-icra table.hz input.i-dosya-sec:checked").count() == 3
    s.click("#cu-icra .i-secim button:has-text('Seçimi kaldır')")
    s.wait_for_function("() => document.querySelector('#cu-icra .i-secim-sayi').textContent === 'Seçili dosya yok'")
    # Başlat: iş gövdesi (mod, dosyalar, süzgeçten) ve bitince listenin yenilenmesi.
    s.click("#cu-icra .sg-kume button[data-tg='banka']")
    govde_sayisi(2)
    s.click("#cu-icra .i-is-grubu button[data-is='haciz']")
    s.wait_for_selector("#cu-icra .teb-plan button:has-text('Başlat (2 dosya)')")
    liste_once = len(LISTE_SORGULARI)
    s.click("#cu-icra .teb-plan button:has-text('Başlat (2 dosya)')")
    bekle(lambda: TARAMALAR)
    g = TARAMALAR[-1]
    assert (g["mod"], g["dosyalar"], g["suzgecten"], g["kesinlesme"], g["banka_cevabi"], g["konu"]) == ("haciz", [1, 2], True, True, False, False), g
    s.wait_for_selector("#cu-icra .i-gt")
    assert s.is_disabled("#cu-icra .i-is-grubu button[data-is='haciz']"), "iş sürerken düğme kapalıdır"
    bekle(lambda: len(LISTE_SORGULARI) > liste_once, 9000)
    s.wait_for_function("() => /Son işlem/.test((document.querySelector('#cu-icra .i-gt') || {}).textContent || '')")
    assert not s.is_disabled("#cu-icra .i-is-grubu button[data-is='haciz']")
    s.screenshot(path=os.path.join(CIKTI, "hz5_is_bitti.png"))
    s.click("#cu-icra .sg-kume button[data-tg='tumu']")
    govde_sayisi(3)

    # 4) Satıra tıklayınca dosya kartı "Haciz" sekmesiyle açılır: dosyanın adımları, evraklar, muhatap başına tebligat
    #    ve cevap, beklenen süre, ret gerekçesi.
    s.click("#cu-icra table.hz tbody.tik:nth-of-type(1) tr:nth-child(2) td[data-s='konu']")
    s.wait_for_selector("#cu-icra .i-panel .hz-kart")
    assert DOSYA_ISTEKLERI and DOSYA_ISTEKLERI[-1] == "1" and KART_ISTEKLERI[-1] == "1", (DOSYA_ISTEKLERI, KART_ISTEKLERI)
    # Tıklanan satırın adımı (taşınmaz, z = 12) kartta işaretlidir.
    assert s.eval_on_selector_all("#cu-icra .i-panel .hz-kart.odak", "x => x.map(k => k.getAttribute('data-z'))") == ["12"]
    assert s.locator("#cu-icra table.hz tbody.sec").count() == 1
    sekme = s.eval_on_selector("#cu-icra .p-sekmeler button.on", "b => [b.getAttribute('data-panel'), b.textContent]")
    assert sekme == ["haciz", "Haciz (4)"], sekme
    kartlar = s.eval_on_selector_all("#cu-icra .i-panel .hz-kart", "x => x.map(k => [k.getAttribute('data-grup'), k.querySelector('.hz-kart-bas b').textContent, k.querySelector('.sg-hap').textContent])")
    assert kartlar == [["islem", "Banka · A BANKASI, B BANKASI +1", "Sonuç bekleniyor"], ["uzere", "Taşınmaz · İZMİR / BORNOVA / ERZENE / 1234/5", "Düşmek üzere"],
                       ["red", "Araç · 35 TST 001", "Reddedildi"], ["var", "Maaş · İŞVEREN 1, İŞVEREN 2 +6", "Haciz uygulandı"]], kartlar
    ilk = s.inner_text("#cu-icra .i-panel .hz-kart[data-grup='islem']")
    for parca in ["3 tebligat: 2 tebliğ, 1 iade", "Cevap · son gün 04.12.2026 · 5 gün", "Evraklar (1)", "İcra Daireleri Haciz Tebliğ Yazısı", "Tebligatlar (3 muhatap)",
                  "tebliğ edildi 24.11.2026", "cevap 26.11.2026: hesap var (1.250,50 TL)", "iade döndü 25.11.2026", "cevap yok"]:
        assert parca in ilk, (parca, ilk)
    assert s.locator("#cu-icra .i-panel .hz-kart[data-grup='islem'] .hz-tebler li").count() == 3 and s.locator("#cu-icra .i-panel .hz-kart[data-grup='islem'] details").count() == 0
    # Uzun liste: iade dönen muhatap açık, cevabı gelen yedi muhatap katlı.
    uzun = "#cu-icra .i-panel .hz-kart[data-grup='var']"
    assert s.locator(uzun + " > .hz-tebler li").count() == 1 and "İŞVEREN 8" in s.inner_text(uzun + " > .hz-tebler")
    assert s.inner_text(uzun + " details summary") == "Cevabı gelen öteki 7 muhatap" and s.locator(uzun + " details .hz-tebler li").count() == 7
    assert not s.is_visible(uzun + " details .hz-tebler")
    s.click(uzun + " details summary")
    assert s.is_visible(uzun + " details .hz-tebler")
    assert "Gerekçe: Araç üzerinde rehin bulunduğundan" in s.inner_text("#cu-icra .i-panel .hz-kart[data-grup='red']")
    assert "son alındığı gün: 28.11.2026" in s.inner_text("#cu-icra .i-panel .p-ic")
    s.screenshot(path=os.path.join(CIKTI, "hz6_dosya_karti.png"))
    # Kartın öteki sekmeleri çalışır; adımı olmayan dosyada "Haciz" sekmesi yoktur ve Borçlular gösterilir.
    s.click("#cu-icra .p-sekmeler button[data-panel='kunye']")
    s.wait_for_function("() => !document.querySelector('#cu-icra .i-panel .hz-kart')")
    s.click("#cu-icra .p-sekmeler button[data-panel='haciz']")
    s.wait_for_selector("#cu-icra .i-panel .hz-kart")
    s.click("#cu-icra table.hz tbody.tik:nth-of-type(3) td[data-s='tur']")
    bekle(lambda: KART_ISTEKLERI[-1] == "3")
    s.wait_for_function("() => document.querySelector('#cu-icra .p-sekmeler button.on') && document.querySelector('#cu-icra .p-sekmeler button.on').getAttribute('data-panel') === 'borclular'")
    assert s.locator("#cu-icra .p-sekmeler button[data-panel='haciz']").count() == 0
    # Araç kartı: son sorgunun haciz ayrıntısı (sıra, mahrumiyetler) ve haciz geçmişi; eski haciz "Yenilendi", düşmüş
    # yazılmaz. Araca bağlı adımlar geçmişin içinde; araca bağlanmayan banka adımı "Öteki haciz adımları"nda.
    s.click("#cu-icra table.hz tbody.tik:nth-of-type(2) td[data-s='tur']")
    bekle(lambda: KART_ISTEKLERI[-1] == "2")
    s.wait_for_selector("#cu-icra .i-panel .hz-varlik")
    sekme = s.eval_on_selector("#cu-icra .p-sekmeler button.on", "b => [b.getAttribute('data-panel'), b.textContent]")
    assert sekme == ["haciz", "Haciz (4)"], sekme
    assert s.eval_on_selector_all("#cu-icra .i-panel .hz-bolum", "x => x.map(b => b.textContent)") == ["Maaş haczi: işverenler (2)", "Araç ve taşınmazlar (1)", "Öteki haciz adımları (1)"]
    # Maaş haczi kartları (kartın Haciz sekmesi): işveren bilgisi, bu işverene maaş haczi gitmiş mi, talep metni; iş atama yalnız dosya penceresinde.
    mk = "#cu-icra .i-panel .hz-maas"
    assert s.eval_on_selector_all(mk, "x => x.map(k => [k.getAttribute('data-durum'), k.querySelector('.hz-kart-bas b').textContent])") == [
        ["gonderilmedi", "ÖRNEK GIDA LTD. ŞTİ."], ["gonderildi", "ESKİ İŞVEREN A.Ş."]]
    mt = s.inner_text(mk + "[data-durum='gonderilmedi']")
    for parca in ["Bu işverene maaş haczi gitmemiş", "4/A özel işveren · VKN 1234567890 · Sicil 123 · işe giriş 01.03.2024 · son prim dönemi 2026/10", "Adres: Konak İzmir",
                  "Alt işveren; asıl işveren ASIL SANAYİ A.Ş. (Yunusemre Manisa)", "Bu dosyada bu işverene maaş haczi talebi yok."]:
        assert parca in mt, (parca, mt)
    et = s.inner_text(mk + "[data-durum='gonderildi']")
    assert "Eski işveren" in et and "Maaş haczi tebliğ edildi" in et and "Talep 10.01.2026 → kabul · tebligat oluşturuldu 12.01.2026 · postaya verildi · tebliğ edildi 15.01.2026 · cevap geldi" in et, et
    assert s.locator(mk + " button[data-adim]").count() == 0, "kartta iş ata yok (dosya penceresinde)"
    s.click(mk + "[data-durum='gonderilmedi'] .hz-talep summary")
    assert s.inner_text(mk + "[data-durum='gonderilmedi'] .hz-talep-metni") == TALEP_OZEL
    vk = "#cu-icra .i-panel .hz-varlik"
    assert s.eval_on_selector(vk, "k => [k.getAttribute('data-grup'), k.querySelector('.hz-kart-bas b').textContent, k.querySelector('.hz-kart-bas .sg-hap').textContent]") \
        == ["uzere", "Araç · 35YNL002 · MARKA X 2018", "Düşmek üzere"]
    metin = s.inner_text(vk)
    for parca in ["Haciz günü 10.01.2026 · Son gün 10.01.2027 (42 gün kaldı)", "Son sorgu: 27.11.2026", "Haciz sıramız 3", "Haciz sıraları ve mahrumiyetler (4)", "Haciz geçmişi (2)",
                  "Bizden önce 2 kayıt · bilinen toplam 15.000,50 TL (1 kayıtta tutar yok)",
                  "10.01.2026 günü yeniden haciz konuldu"]:
        assert parca in metin, (parca, metin)
    assert "Düştü" not in metin and "düşmüş" not in metin.lower(), metin
    gecmis = s.eval_on_selector_all(vk + " .hz-gecmis > li", "x => x.map(l => [l.getAttribute('data-z'), l.querySelector('.ust b').textContent, l.querySelector('.ust .sg-hap').textContent])")
    assert gecmis == [["22", "10.01.2026", "Düşmek üzere"], ["23", "01.03.2024", "Yenilendi"]], gecmis
    # Adımlar katlı; açınca zincir kartı (başlığıyla).
    assert s.locator(vk + " .hz-gecmis details[open]").count() == 0
    s.click(vk + " .hz-gecmis > li[data-z='23'] details summary")
    assert "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı" in s.inner_text(vk + " .hz-gecmis > li[data-z='23'] details .hz-kart")
    # Haciz sıraları: açık tablo; eski haczimiz "düşmüş" değil, sırasız; bizim satırımız vurgulu; başlıkta süzgeç ve sıralama.
    st = vk + " .hz-siralar table.dp-tablo"
    tablo = s.inner_text(st)
    assert "Bizim haczimiz (eski)" in tablo and "Düşmüş" not in tablo, tablo
    assert s.eval_on_selector_all(st + " thead th button", "x => x.map(b => b.textContent)") == ["Sıra", "Tarih", "Tür", "Daire / kurum", "Dosya no", "Tutar", "Durum"]
    satirlar = s.eval_on_selector_all(st + " tbody tr", "x => x.map(r => [r.cells[0].textContent, r.cells[4].textContent, r.cells[5].textContent, r.className])")
    assert satirlar == [["—", "2026/902", "—", "hz-sirasiz"], ["1", "1234567890A1234567", "15.000,50 TL", ""], ["2", "2025/10", "—", ""], ["3", "2026/902", "—", "hz-bizim"]], satirlar
    s.click(st + " thead th:nth-child(1) button")
    assert s.eval_on_selector_all(st + " tbody tr", "x => x.map(r => r.cells[0].textContent)") == ["1", "2", "3", "—"]
    assert s.locator(st + " tbody tr.hz-bizim").count() == 1, "sıralayınca da bizim satır vurgulu"
    s.fill(st + " thead th:nth-child(3) input", "kamu")
    assert s.locator(st + " tbody tr").count() == 1
    s.fill(st + " thead th:nth-child(3) input", "")
    # Tıklanan satırın adımı (banka, z 21) işaretli.
    assert s.eval_on_selector_all("#cu-icra .i-panel .hz-kart.odak", "x => x.map(k => k.getAttribute('data-z'))") == ["21"]
    s.screenshot(path=os.path.join(CIKTI, "hz6b_arac_karti.png"))
    # Karşıtlık: yeni öğeler, bütün temalarda.
    dusuk = []
    for tema in ["armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "uyap", "koyu"]:
        s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
        s.wait_for_timeout(60)
        for secici in ["#cu-icra .i-panel .hz-bolum", "#cu-icra .i-panel .hz-gecmis .sg-hap", "#cu-icra .i-panel .hz-gecmis .alt", "#cu-icra .i-panel .hz-gecmis .ust b",
                       "#cu-icra .i-panel .hz-gecmis summary", "#cu-icra .i-panel .hz-varlik .chip", "#cu-icra .i-panel .hz-varlik .hz-kart-bas .sg-hap"]:
            dusuk += [(tema, secici, round(o["oran"], 2), o["metin"]) for o in s.evaluate(KARSITLIK, secici) if o["oran"] < 4.5]
    s.evaluate("document.documentElement.setAttribute('data-cu-tema', 'armonia')")
    assert not dusuk, dusuk
    # Borçlular sekmesi: araç kimliği var, haciz etiketleri ve mahrumiyetler yok; Haciz sekmesine bağlantı.
    s.click("#cu-icra .p-sekmeler button[data-panel='borclular']")
    s.wait_for_selector("#cu-icra .i-panel .i-kart .ad")
    borclular = s.inner_text("#cu-icra .i-panel .p-ic")
    assert "35YNL002 · MARKA X 2018" in borclular and "Haciz sıramız" not in borclular and "Mahrumiyetler" not in borclular, borclular
    s.click("#cu-icra .i-panel button:has-text('Haciz sekmesi')")
    s.wait_for_selector("#cu-icra .i-panel .hz-varlik")

    # Dosya penceresi (1. aşama): paneldeki düğmeyle tam ekran; Nedir / Ne oldu / Ne yapılacak. 1366×728 ekranda.
    s.set_viewport_size({"width": 1366, "height": 728})
    istek_once = len(KART_ISTEKLERI)
    s.click("#cu-icra .i-panel .i-dp-ac")
    s.wait_for_selector("#cu-dp .dp-sekmeler button.on[data-dp='nedir']")
    assert s.eval_on_selector_all("#cu-dp .dp-sekmeler button", "x => x.map(b => b.textContent)") == ["Nedir", "Ne oldu", "Ne yapılacak"]
    kutu = s.eval_on_selector("#cu-dp", "el => { const r = el.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.right), innerWidth, document.documentElement.scrollWidth - innerWidth]; }")
    assert kutu[0] == 0 and kutu[1] == kutu[2] and kutu[3] <= 0, kutu
    bilgi = s.inner_text("#cu-dp [data-bolum='bilgi']")
    for parca in ["Dosya bilgileri", "2024/2210", "İlamsız Takip", "Genel Haciz Yolu", "Örnek 7 ödeme emri", "Kesinleşme süresi", "7 gün (İlamsız)", "Büro durumu", "28.11.2026 14:05"]:
        assert parca in bilgi, (parca, bilgi)
    hesap = s.inner_text("#cu-dp [data-bolum='hesap']")
    assert "12.500,50 TL" in hesap and "570,25 TL" in hesap and "henüz alınmadı" in hesap, hesap
    assert MALI["istek"] == 1 and s.locator("#cu-dp [data-bolum='hesap'] .dp-mali-al button.ana").count() == 1
    taraf = "#cu-dp [data-bolum='taraflar']"
    assert s.locator(taraf + " tbody tr").count() == 2
    assert s.eval_on_selector_all(taraf + " thead th button", "x => x.map(b => b.textContent)") == ["Rol", "Ad", "Kimlik", "Vekil", "Büro durumu", "Kesinleşme", "Tebligat", "Adres"]
    adres = s.inner_text(taraf + " .dp-adres")
    assert "Mernis (12.10.2026 09:30)" in adres and "Tebligat adresi" in adres and "Adresler farklı" in adres, adres
    # Sütun süzgeci ve sıralama.
    s.fill(taraf + " thead th:nth-child(1) input", "borç")
    assert s.locator(taraf + " tbody tr").count() == 1 and s.inner_text(taraf + " .dp-sayi") == "1 / 2 satır"
    s.fill(taraf + " thead th:nth-child(1) input", "")
    s.click(taraf + " thead th:nth-child(2) button")
    s.click(taraf + " thead th:nth-child(2) button")
    assert s.inner_text(taraf + " tbody tr:first-child td:nth-child(2)").startswith("ÖRNEK BANKASI"), "Ad azalan sırada önce Ö"
    assert s.inner_text(taraf + " thead th:nth-child(2) button") == "Ad ▼"
    s.screenshot(path=os.path.join(CIKTI, "dp1_nedir.png"))
    # Borçlunun büro durumu buradan değişir.
    s.select_option(taraf + " select", "pasif")
    bekle(lambda: any(u == "borclu_islem_durumu" and g == {"bag": 201, "durum": "pasif"} for u, g in POSTLAR))
    s.wait_for_selector("#cu-dp .dp-sekmeler button.on[data-dp='nedir']")

    # Ne oldu: alt alta açılır bölümler; dikkat isteyen (düşmek üzere araç) açık gelir.
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    s.wait_for_selector("#cu-dp .dp-bolum")
    bolumler = s.eval_on_selector_all("#cu-dp .dp-bolum", "x => x.map(b => [b.getAttribute('data-bolum'), b.querySelector('summary .ad').textContent, b.querySelector('summary .ozet').textContent, b.open])")
    assert [b[0] for b in bolumler] == ["kesin", "teb", "sorgu", "haciz", "tahsilat", "odeme_gelen", "odeme_giden", "safahat", "belgeler", "iliskili", "gecmis", "notlar"], bolumler
    ozet = {b[0]: b[2] for b in bolumler}
    assert ozet["kesin"] == "1 borçludan 1'i kesinleşti" and ozet["teb"] == "1 tebligat · son 20.01.2025", ozet
    # Telefon (1.12.2026, kullanıcı bulgusu: "Ne oldu"da düğmeler bütün pencereyi kaplıyor): 390×844, mobil kip.
    s.set_viewport_size({"width": 390, "height": 844})
    s.evaluate("document.documentElement.classList.add('cu-dar', 'cu-mobil')")
    s.wait_for_timeout(300)
    s.screenshot(path=os.path.join(CIKTI, "dp_mobil_ne_oldu.png"))
    MOBIL_OLCUM.append(s.evaluate(MOBIL_JS))
    s.evaluate("document.documentElement.classList.remove('cu-dar', 'cu-mobil')")
    s.set_viewport_size({"width": 1366, "height": 728})
    s.wait_for_timeout(200)
    assert ozet["sorgu"] == "2 sorgu sonucu · son 27.11.2026 10:00 · haciz talebi 0 / 2 olumlu sonuçta gönderildi", ozet
    assert ozet["haciz"] == "1 araç / taşınmaz · 1 düşmek üzere · 1 öteki haciz adımı · 2 işveren (1'ine maaş haczi gitmemiş)", ozet
    assert ozet["iliskili"] == "1 bağlı icra dosyası" and ozet["tahsilat"] == "UYAP'tan alınmadı", ozet
    assert [b[0] for b in bolumler if b[3]] == ["sorgu", "haciz"], "haciz talebi gönderilmemiş olumlu sonuç dikkat ister: %r" % bolumler
    assert s.locator("#cu-dp .dp-bolum[data-bolum='haciz'] .hz-varlik").count() == 1
    # Açılır kapanır kartlar (01.12.2026): Ne oldu → Haciz'de araç / taşınmaz ve öteki adım kartları kapalı başlar,
    # özet satırı görünür; tıklayınca açılır; "Kartların hepsini aç" hepsini açar; durum yeniden çizimde korunur.
    hb = "#cu-dp .dp-bolum[data-bolum='haciz']"
    s.evaluate("document.querySelector(\"%s\").open = true" % hb)
    s.wait_for_selector(hb + " details.cu-katla")
    katli = s.eval_on_selector_all(hb + " details.cu-katla", "l => l.map(x => [x.open, x.querySelector('summary').innerText.replace(/\\s+/g, ' ')])")
    assert katli and not any(k[0] for k in katli), katli
    print("KATLI KARTLAR:", katli)
    s.click(hb + " details.cu-katla.hz-varlik > summary")
    assert s.eval_on_selector(hb + " details.cu-katla.hz-varlik", "x => x.open")
    s.screenshot(path=os.path.join(CIKTI, "dp2c_haciz_katla.png"))
    if len(katli) > 1:
        assert s.inner_text(hb + " .cu-katla-hepsi") == "Kartların hepsini kapat"
        s.click(hb + " .cu-katla-hepsi")
        assert not any(s.eval_on_selector_all(hb + " details.cu-katla", "l => l.map(x => x.open)"))
        s.click(hb + " .cu-katla-hepsi")
        assert all(s.eval_on_selector_all(hb + " details.cu-katla", "l => l.map(x => x.open)"))
    s.evaluate("document.querySelector(\"%s\").open = false" % hb)
    # Kapalı bölüm açılınca çizilir; atlama çubuğu bölümü açar.
    assert s.locator("#cu-dp .dp-bolum[data-bolum='iliskili'] table").count() == 0
    s.click("#cu-dp .dp-atla button[data-atla='iliskili']")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='iliskili'][open] table")
    assert "Uşak İcra Dairesi 2025/77" in s.inner_text("#cu-dp .dp-bolum[data-bolum='iliskili']") and BAG_ISTEKLERI[-1] == {"durum": "hepsi", "dosya": "2"}
    s.click("#cu-dp .dp-bolum[data-bolum='teb'] summary")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='teb'][open] table")
    assert "RR123" in s.inner_text("#cu-dp .dp-bolum[data-bolum='teb']")
    s.screenshot(path=os.path.join(CIKTI, "dp2_ne_oldu.png"))
    # Tebligatlar: mazbata sütunu ve (fiziki tebligatta) bağlama düğmesi (1.12.2026).
    s.evaluate("document.querySelector(\"#cu-dp [data-bolum='teb']\").open = true")
    s.wait_for_selector("#cu-dp [data-bolum='teb'] table.dp-tablo")
    teb_bas = s.eval_on_selector_all("#cu-dp [data-bolum='teb'] thead th button", "x => x.map(b => b.textContent.replace(/ [▲▼]$/, ''))")
    assert teb_bas[-1] == "Mazbata", teb_bas
    print("TEB MAZBATA HÜCRESİ:", s.inner_text("#cu-dp [data-bolum='teb'] tbody tr:first-child td:last-child"))
    # Sorgu sonuçlarının tamamı borçlu başına (1.12.2026): Sorgu sekmesindeki borçlu panelinin sonuç kısmı, düğmesiz.
    sorgu_b = "#cu-dp [data-bolum='sorgu']"
    s.evaluate("document.querySelector(\"#cu-dp [data-bolum='sorgu']\").open = true")
    s.wait_for_selector(sorgu_b + " .dp-sorgu-sonuc")
    sonuc = s.inner_text(sorgu_b + " .dp-sorgu-sonuc")
    assert "sorgusu" in sonuc and s.locator(sorgu_b + " .dp-sorgu-sonuc .i-eylem").count() == 0, sonuc[:300]
    s.evaluate("document.querySelector(\"#cu-dp [data-bolum='sorgu'] .dp-sorgu-sonuc\").scrollIntoView({block: 'start'})")
    s.wait_for_timeout(200)
    s.screenshot(path=os.path.join(CIKTI, "dp2b_sorgu_sonuclari.png"))
    # Tahsilat bölümü alınmamışken düğme gösterir.
    s.click("#cu-dp .dp-bolum[data-bolum='tahsilat'] summary")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='tahsilat'][open] .dp-mali-al button")
    assert "Borç tahsilatları UYAP'tan henüz alınmadı." in s.inner_text("#cu-dp .dp-bolum[data-bolum='tahsilat']")
    s.click("#cu-dp .dp-bolum[data-bolum='tahsilat'] summary")

    # 2. aşama: "Hesabı ve tahsilatları UYAP'tan al" → plan kutusu (3 istek) → tek dosya işi → kayıtlı veri gösterilir.
    s.click("#cu-dp .dp-sekmeler button[data-dp='nedir']")
    s.click("#cu-dp [data-bolum='hesap'] .dp-mali-al button")
    s.wait_for_selector("#cu-dp [data-bolum='hesap'] .dp-mali-al.sg-kutu")
    plan = s.inner_text("#cu-dp [data-bolum='hesap'] .dp-mali-al")
    assert "UYAP'a 3 istek" in plan and "Başlat (3 istek)" in plan, plan
    assert not DOSYA_ISI["govdeler"], "plan kutusu açılınca istek gitmez"
    s.click("#cu-dp [data-bolum='hesap'] .dp-mali-al button:has-text('Vazgeç')")
    s.wait_for_selector("#cu-dp [data-bolum='hesap'] .dp-mali-al:not(.sg-kutu)")
    s.click("#cu-dp [data-bolum='hesap'] .dp-mali-al button")
    s.click("#cu-dp [data-bolum='hesap'] .dp-mali-al button:has-text('Başlat')")
    bekle(lambda: DOSYA_ISI["govdeler"])
    assert DOSYA_ISI["govdeler"] == [{"dosya": 2, "taraf": False, "tebligat": False, "mali": True}], DOSYA_ISI
    s.wait_for_selector("#cu-dp [data-bolum='hesap'] .dp-hesap-bakiye")
    hesap = s.inner_text("#cu-dp [data-bolum='hesap']")
    for parca in ["Takipte Kesinlesen Miktar", "12.500,50 TL", "Yatan Para", "1.500,00 TL", "Bakiye Borç Miktari", "11.800,75 TL", "30.11.2026 21:10"]:
        assert parca in hesap, (parca, hesap)
    assert "henüz alınmadı" not in hesap and MALI["istek"] == 2, (hesap, MALI)
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    s.wait_for_selector("#cu-dp .dp-bolum")
    ozet = dict(s.eval_on_selector_all("#cu-dp .dp-bolum", "x => x.map(b => [b.getAttribute('data-bolum'), b.querySelector('summary .ozet').textContent])"))
    assert ozet["tahsilat"] == "2 tahsilat · toplam 1.500,00 TL · son 20.11.2026", ozet
    assert ozet["odeme_gelen"] == "1 ödeme · toplam 427,60 TL · son 01.09.2026" and ozet["odeme_giden"] == "1 reddiyat · toplam 300,00 TL · son 25.11.2026", ozet
    # Safahat (01.12.2026): alınmamışken düğme → plan kutusu (2 istek) → tek dosya işi {safahat: true} → tablo.
    assert ozet["safahat"] == "UYAP'tan alınmadı", ozet
    sb = "#cu-dp .dp-bolum[data-bolum='safahat']"
    s.click(sb + " summary")
    s.wait_for_selector(sb + "[open] .dp-mali-al button")
    s.click(sb + " .dp-mali-al button")
    s.wait_for_selector(sb + " .dp-mali-al.sg-kutu")
    plan = s.inner_text(sb + " .dp-mali-al")
    assert "UYAP'a 2 istek" in plan and "Başlat (2 istek)" in plan, plan
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(sb + " .dp-mali-al button:has-text('Başlat')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "safahat": True}, DOSYA_ISI
    s.wait_for_selector(sb + " table.dp-tablo")
    saf = s.inner_text(sb)
    for parca in ["Banka haczi talebi kabul edildi.", "Haciz Talebi", "Tamamlandı", "Takip Açılışı", "UYAP'tan alındı: 01.12.2026 22:40"]:
        assert parca in saf, (parca, saf)
    assert s.inner_text(sb + " summary .ozet") == "2 kayıt · son 12.11.2026", s.inner_text(sb + " summary .ozet")
    s.screenshot(path=os.path.join(CIKTI, "dp3b_safahat.png"))
    s.click(sb + " summary")
    s.click("#cu-dp .dp-bolum[data-bolum='tahsilat'] summary")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='tahsilat'][open] table")
    tb = "#cu-dp .dp-bolum[data-bolum='tahsilat']"
    assert s.eval_on_selector_all(tb + " thead th button", "x => x.map(b => b.textContent)") == ["Tarih", "Tür", "Tutar", "Tahsil harcı", "Kalan", "Ödeyen", "Makbuz"]
    assert "Kalan 1.200,00 TL" in s.inner_text(tb + " .dp-not")
    s.click(tb + " thead th:nth-child(3) button")
    assert s.inner_text(tb + " tbody tr:first-child td:nth-child(3)") == "500,00 TL", "tutar artan sırada"
    s.click(tb + " thead th:nth-child(1) button")
    s.click(tb + " thead th:nth-child(1) button")
    assert s.inner_text(tb + " tbody tr:first-child td:nth-child(1)") == "20.11.2026 10:00", "tarih azalan sırada"
    s.fill(tb + " thead th:nth-child(2) input", "maaş")
    assert s.inner_text(tb + " .dp-sayi") == "1 / 2 satır"
    s.fill(tb + " thead th:nth-child(2) input", "")
    s.click("#cu-dp .dp-bolum[data-bolum='odeme_giden'] summary")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='odeme_giden'][open] table")
    assert "Alacaklıya Ödeme" in s.inner_text("#cu-dp .dp-bolum[data-bolum='odeme_giden']")
    s.click("#cu-dp .dp-bolum[data-bolum='odeme_gelen'] summary")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='odeme_gelen'][open] table")
    assert "Başvurma Harcı" in s.inner_text("#cu-dp .dp-bolum[data-bolum='odeme_gelen']")
    s.screenshot(path=os.path.join(CIKTI, "dp3_tahsilat.png"))

    # 3. aşama: İletişim notları (eski adı "Görüşme ve dosya notları"). Form: tarih-saat, şekil, görüşülen, görüşmeyi yapan, not.
    nb = "#cu-dp .dp-bolum[data-bolum='notlar']"
    assert s.inner_text(nb + " summary .ad") == "İletişim notları" and s.inner_text(nb + " summary .ozet") == "Not yok"
    assert s.inner_text("#cu-dp .dp-atla button[data-atla='notlar']") == "İletişim notları"
    assert "Görüşme ve dosya" not in s.inner_text("#cu-dp")
    s.click("#cu-dp .dp-atla button[data-atla='notlar']")
    s.wait_for_selector(nb + "[open] .dp-nf")
    form = s.inner_text(nb + " .dp-nf")
    for parca in ["Tarih ve saat", "Görüşme şekli", "Görüşülen", "Görüşmeyi yapan", "Not", "Notu kaydet", "silinemez"]:
        assert parca in form, (parca, form)
    assert s.input_value(nb + " .dp-nf input[type=text][list$='-kullanicilar']") == "Ayşe Avukat", "görüşmeyi yapan: oturumdaki kişi"
    assert s.input_value(nb + " .dp-nf select") == "telefon"
    assert len(s.input_value(nb + " .dp-nf input[type=datetime-local]")) == 16
    assert s.eval_on_selector_all(nb + " datalist[id$='-taraflar'] option", "x => x.map(o => o.value)"), "taraflar öneri olarak"
    assert "Bu dosyada iletişim notu yok." in s.inner_text(nb)
    # Boş not gönderilmez.
    s.click(nb + " .dp-nf button.ana")
    assert "Not boş olamaz." in s.inner_text(nb + " .dp-nf-hata") and not NOTLAR["postlar"]
    s.fill(nb + " .dp-nf input[type=datetime-local]", "2026-11-29T15:30")
    s.select_option(nb + " .dp-nf select", "yuz_yuze")
    s.fill(nb + " .dp-nf input[list$='-taraflar']", "KAYA İNŞAAT LTD. ŞTİ. (Borçlu)")
    s.fill(nb + " .dp-nf input[list$='-kullanicilar']", "Mehmet Katip")
    s.fill(nb + " .dp-nf textarea", "Ödeme sözü verdi.\nAy sonunda arayacak.")
    s.click(nb + " .dp-nf button.ana")
    bekle(lambda: NOTLAR["liste"])
    assert NOTLAR["postlar"][-1] == {"dosya": 2, "zaman": "2026-11-29T15:30", "sekil": "yuz_yuze", "gorusulen": "KAYA İNŞAAT LTD. ŞTİ. (Borçlu)",
                                     "gorusen": "Mehmet Katip", "metin": "Ödeme sözü verdi.\nAy sonunda arayacak.", "taraf_id": None}, NOTLAR["postlar"]
    s.wait_for_selector(nb + "[open] table.dp-tablo")
    assert s.eval_on_selector_all(nb + " thead th button", "x => x.map(b => b.textContent)") == ["Tarih", "Şekil", "Görüşülen", "Görüşmeyi yapan", "Not", "Ödeme sözü / iş", "Yazan"]
    satir = s.inner_text(nb + " tbody tr:first-child")
    for parca in ["29.11.2026 15:30", "Yüz yüze", "KAYA İNŞAAT", "Mehmet Katip", "Ay sonunda arayacak.", "Ayşe Avukat"]:
        assert parca in satir, (parca, satir)
    assert s.inner_text(nb + " summary .ozet") == "1 not · son 29.11.2026 15:30 · KAYA İNŞAAT LTD. ŞTİ. (Borçlu)"
    # Kayıttan sonra form boşalır (görüşmeyi yapan yine ben); silme / düzeltme düğmesi yok.
    assert s.input_value(nb + " .dp-nf textarea") == "" and s.input_value(nb + " .dp-nf input[list$='-kullanicilar']") == "Ayşe Avukat"
    assert s.locator(nb + " button:has-text('Sil'), " + nb + " button:has-text('Düzelt')").count() == 0
    # Yazılan taslak başka bir yeniden çizimde kaybolmaz.
    s.fill(nb + " .dp-nf textarea", "taslak")
    s.click("#cu-dp .dp-sekmeler button[data-dp='nedir']")
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    s.wait_for_selector(nb + "[open] .dp-nf")
    assert s.input_value(nb + " .dp-nf textarea") == "taslak"
    s.fill(nb + " .dp-nf textarea", "")
    s.locator(nb).scroll_into_view_if_needed()
    s.screenshot(path=os.path.join(CIKTI, "dp4_notlar.png"))

    # SGK ayrıntısı: Ne oldu → Sorgu sonuçları; alt sorgu başına tablo, kayıt çıkmayan tek satır.
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='sorgu']")
    sb = "#cu-dp .dp-bolum[data-bolum='sorgu']"
    if not s.eval_on_selector(sb, "el => el.open"):
        s.click(sb + " summary")
    s.wait_for_selector(sb + " .dp-sgk[open] table")
    sgk = s.inner_text(sb + " .dp-sgk")
    for parca in ["SGK ayrıntısı · LİSTE BORÇLUSU İKİ", "2 / 3 alt sorguda kayıt", "SSK Çalışanı (1 kayıt)", "ÖRNEK GIDA LTD.", "Konak İzmir", "1234567890",
                  "İlk işe giriş", "01.02.2020", "ASIL SANAYİ A.Ş.", "Yunusemre Manisa", "emekli kaydı bulunmamaktadır", "BORÇLU İŞ YERİ", "Lokanta",
                  "Yeni şube", "AHMET YÖNETİCİ (İŞVEREN)", "d. 01.01.1980 İzmir", "İş yeri yetkilileri (1)", "MEHMET YETKİLİ", "ALİ / AYŞE", "R1"]:
        assert parca in sgk, (parca, sgk)
    assert s.locator(sb + " .dp-sgk table.dp-tablo").count() == 3
    assert s.eval_on_selector_all(sb + " .dp-sgk table:first-of-type thead th button", "x => x.map(b => b.textContent)")[:3] == ["İş yeri", "Kimlik", "Giriş / çıkış"]
    s.locator(sb + " .dp-sgk").scroll_into_view_if_needed()
    s.screenshot(path=os.path.join(CIKTI, "dp5_sgk.png"))

    # Ne yapılacak: işler + borçlu sorguları (kartın düğmeleri; pencere kapanmaz).
    s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
    s.wait_for_selector("#cu-dp button:has-text('Yalnız tebligatları al')")
    assert s.locator("#cu-dp button:has-text('Hesabı ve tahsilatları UYAP')").count() == 1
    # Pencere açıkken panel veriyi yeniden istemez (yalnız durum değişikliğinden ve tek dosya işinden sonra tazelendi); UYAP'a istek yok.
    # +1: safahat işinin bitişi (01.12.2026).
    assert len(KART_ISTEKLERI) == istek_once + 3, (istek_once, KART_ISTEKLERI)
    assert s.locator("#cu-dp button:has-text('Safahatı UYAP')").count() == 1
    # Yapılacaklar (01.12.2026): kayıtlı durumdan çıkan liste; olumlu sorguda haciz gitmemiş iki sonuç başta.
    yp = "#cu-dp [data-bolum='yapilacaklar']"
    s.wait_for_selector(yp)
    yp_metin = s.inner_text(yp)
    print("YAPILACAKLAR:", yp_metin.replace("\n", " | ")[:600])
    assert s.eval_on_selector("#cu-dp .dp-sayfa, #cu-dp", "x => !!x.querySelector('[data-bolum=yapilacaklar]')")
    assert "haciz talebi gönderilmedi" in yp_metin, yp_metin
    assert "Safahat alınmadı" not in yp_metin and "Dosya hesabı ve tahsilatlar alınmadı" not in yp_metin, "ikisi de alındı"
    s.screenshot(path=os.path.join(CIKTI, "dp11_yapilacaklar.png"))
    # "Sorgu sonuçlarında göster" → Ne oldu, Sorgu sonuçları bölümü açık.
    gb = s.locator(yp + " button:has-text('Sorgu sonuçlarında göster')")
    if gb.count():
        gb.first.click()
        s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='sorgu'][open]")
        s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
        s.wait_for_selector("#cu-dp button:has-text('Yalnız tebligatları al')")
    assert not TARAMALAR or all(t.get("mod") == "haciz" for t in TARAMALAR)
    assert s.locator("#cu-dp button:has-text('Borçluyu sorgula')").count() == 0
    sk = "#cu-dp [data-bolum='sorgular']"
    assert s.locator(sk + " .dp-sorgu-borclu").count() == 1 and "LİSTE BORÇLUSU İKİ" in s.inner_text(sk)
    dugmeler = s.eval_on_selector_all(sk + " .dp-sorgu-borclu button", "x => x.map(b => b.textContent)")
    for ad in ["Banka sorgula", "Araç sorgula", "Tapu sorgula", "SGK sorgula ▾", "SGK Haciz sorgula", "Posta Çeki sorgula", "Firma sorgula", "Mernis adresi sorgula", "İcra Dosyası sorgula"]:
        assert ad in dugmeler, (ad, dugmeler)
    assert "SSK Çalışanı" not in s.inner_text(sk + " .dp-sorgu-borclu").replace("SGK", ""), "sonuçlar burada tekrarlanmaz (seçim kutusu kapalı)"
    s.screenshot(path=os.path.join(CIKTI, "dp6_sorgular.png"))
    once = len(DOSYA_ISI["govdeler"])
    s.click(sk + " button:has-text('SGK sorgula ▾')")
    s.click(sk + " button:has-text('SGK sorgusunu başlat')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > once)
    g = DOSYA_ISI["govdeler"][-1]
    assert g["dosya"] == 2 and g["sorgu"]["borclular"] == [201] and g["sorgu"]["turler"] == ["sgk"] and sorted(g["sorgu"]["sgk_alt"]) == ["isyeri", "ssk_calisan"], g
    assert s.locator("#cu-dp").count() == 1, "pencere açık kalır"
    s.wait_for_timeout(300)
    s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
    s.wait_for_selector("#cu-dp [data-bolum='sorgular']")


    # ── 4. aşama: iş listesi ──
    # Açılışta İş Listesi okunur (dosya kimliği + künye); üstteki şeritte açık işler ve "+ İş ata".
    assert ISLER["sorgular"] and ISLER["sorgular"][0]["dosya"] == "2" and ISLER["sorgular"][0]["dosya_no"] == "2024/2210", ISLER["sorgular"]
    assert "tamamlandi" in ISLER["sorgular"][0]["durum"]
    serit = s.inner_text("#cu-dp .dp-serit")
    assert "Açık işler: 1 (1 gecikti)" in serit and "Takyidat kontrol" in serit and "Mehmet Katip" in serit and "5 gün gecikti" in serit, serit
    assert s.locator("#cu-dp .dp-serit.gec").count() == 1
    # Ne yapılacak → İş listesi: açık + biten (açık üstte), sütun başlığında süzgeç.
    s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
    il = "#cu-dp [data-bolum='isler']"
    s.wait_for_selector(il + " table.dp-tablo")
    assert s.eval_on_selector_all(il + " thead th button", "x => x.map(b => b.textContent)") == ["Durum", "İş", "Etiket", "Sorumlu", "Son gün", "Sonuç", "İşlem"]
    satirlar = s.eval_on_selector_all(il + " tbody tr", "x => x.map(r => r.innerText)")
    assert len(satirlar) == 2 and "Takyidat" in satirlar[0] and "Müvekkile bildirim" in satirlar[1] and "Bilgi verildi" in satirlar[1], satirlar
    assert s.locator(il + " tbody tr:nth-child(2) button:has-text('Tamamla')").count() == 0, "biten işte düğme yok"
    # Açılır kart: özet satırı; kapatınca tablo gizlenir, durum korunur.
    assert s.inner_text(il + " > summary .ozet") == "1 açık · 1 gecikti · 1 biten", s.inner_text(il + " > summary")
    s.click(il + " > summary")
    s.wait_for_function("() => !document.querySelector(\"#cu-dp [data-bolum='isler']\").open")
    s.click("#cu-dp .dp-sekmeler button[data-dp='nedir']")
    s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
    s.wait_for_selector(il + ":not([open])")
    s.click(il + " > summary")
    s.wait_for_selector(il + "[open] table.dp-tablo")
    # Hızlı düğme: ertesi güne aktar (neden zorunlu) — pencerenin içindeki kutuda.
    s.click("#cu-dp .dp-serit .dp-is[data-is='1'] button:has-text('Ertesi güne aktar')")
    s.wait_for_selector("#cu-dp .dp-pk")
    assert s.inner_text("#cu-dp .dp-pk h3") == "Ertesi güne aktar"
    s.click("#cu-dp .dp-pk button.ana")
    assert "Aktarma nedenini yazın." in s.inner_text("#cu-dp .dp-pk .dp-nf-hata")
    # Esc önce kutuyu kapatır, pencere kalır.
    s.keyboard.press("Escape")
    s.wait_for_function("() => !document.querySelector('#cu-dp .dp-pk')")
    assert s.locator("#cu-dp").count() == 1
    s.click("#cu-dp .dp-serit .dp-is[data-is='1'] button:has-text('Ertesi güne aktar')")
    s.fill("#cu-dp .dp-pk textarea", "Tapu cevabı gelmedi")
    s.fill("#cu-dp .dp-pk input[type=date]", "2026-12-02")
    s.click("#cu-dp .dp-pk button.ana")
    bekle(lambda: any(u == "is/ertele" for u, _ in ISLER["postlar"]))
    assert ("is/ertele", {"id": 1, "yeni_tarih": "2026-12-02", "gerekce": "Tapu cevabı gelmedi"}) in ISLER["postlar"], ISLER["postlar"]
    s.wait_for_function("() => !document.querySelector('#cu-dp .dp-pk') && !document.querySelector('#cu-dp .dp-serit.gec')")
    assert "02.12.2026" in s.inner_text("#cu-dp .dp-serit")

    # Sorgu sonuçları: haciz talebi gönderildi mi + adım ve iş. "Haciz talebi gönder" şimdilik boş düğme (istek yok).
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    sb = "#cu-dp .dp-bolum[data-bolum='sorgu']"
    s.wait_for_selector(sb + "[open] table.dp-tablo")
    basl = s.eval_on_selector_all(sb + " > .dp-bolum-ic > .dp-tablo-kap thead th button", "x => x.map(b => b.textContent)")
    assert basl == ["Borçlu", "Sorgu", "Zaman", "Sonuç", "Ayrıntı", "Haciz talebi", "Haciz adımı ve iş"], basl
    arac = sb + " > .dp-bolum-ic > .dp-tablo-kap tbody tr:has(td:text-is('Araç'))"
    assert "Gönderilmedi" in s.inner_text(arac)
    once_p = len(POSTLAR)
    s.click(arac + " button[data-haciz-gonder='arac']")
    s.wait_for_timeout(150)
    assert len(POSTLAR) == once_p, "haciz talebi gönder: henüz istek yok"
    s.click(arac + " button[data-adim='h-hz-talep']")
    s.wait_for_selector("#cu-dp .dp-pk")
    _v = s.input_value("#cu-dp .dp-pk input[type=text]"); assert _v == "LİSTE BORÇLUSU İKİ – Haciz talep et (Araç)", ascii(_v)
    assert s.input_value("#cu-dp .dp-pk select[id$='-taraf']") == "201" and s.input_value("#cu-dp .dp-pk select[id$='-sablon']") == "20"
    assert s.input_value("#cu-dp .dp-pk select[id$='-sorumlu']") == "2", "varsayılan sorumlu: dosyadaki son işin sorumlusu"
    assert s.eval_on_selector("#cu-dp .dp-pk .dp-cip:has-text('Haciz')", "b => b.disabled && b.classList.contains('sec')"), "şablon etiketi sabit"
    s.click("#cu-dp .dp-pk .dp-cip:has-text('Takip Kesinleştirme')")
    s.click("#cu-dp .dp-pk button.ana")
    bekle(lambda: any(u == "is/ac" for u, _ in ISLER["postlar"]))
    ac = [g for u, g in ISLER["postlar"] if u == "is/ac"][-1]
    assert (ac["konu"], ac["taraf_id"], ac["sablon_id"], ac["dosya_id"], ac["sorumlu_id"], ac["etiketler"]) == ("haciz:arac", 201, 20, 2, 2, [10]), ac
    s.wait_for_selector(arac + " .dp-adim .dp-is")
    assert s.locator(arac + " button[data-adim='h-hz-talep']").count() == 0, "açık iş varken aynı adım için ikinci iş önerilmez"
    assert s.locator(arac + " select.dp-adim-sec").count() == 1
    sgk = sb + " > .dp-bolum-ic > .dp-tablo-kap tbody tr:has(td:text-is('SGK'))"
    assert "Maaş" in s.inner_text(sgk) and s.locator(sgk + " button[data-adim='h-hz-talep']").count() == 1, "SGK çalışan kaydı → maaş haczi"
    # Maaş satırı işveren başına: yalnız güncel işveren; adım işverenin adıyla; konu işverene özel.
    assert s.eval_on_selector_all(sgk + " .dp-maas-isv b", "x => x.map(b => b.textContent)") == ["ÖRNEK GIDA LTD. ŞTİ."]
    assert "Bu işverene maaş haczi gitmemiş" in s.inner_text(sgk)
    s.click(sgk + " button[data-adim='h-hz-talep']")
    s.wait_for_selector("#cu-dp .dp-pk")
    _v = s.input_value("#cu-dp .dp-pk input[type=text]"); assert _v == "LİSTE BORÇLUSU İKİ – Haciz talep et (ÖRNEK GIDA LTD. ŞTİ.)", ascii(_v)
    assert s.input_value("#cu-dp .dp-pk textarea") == TALEP_OZEL, "açıklamada talep metni"
    s.click("#cu-dp .dp-pk button.ana")
    bekle(lambda: [g for u, g in ISLER["postlar"] if u == "is/ac" and g["konu"].startswith("haciz:maas")])
    ac = [g for u, g in ISLER["postlar"] if u == "is/ac"][-1]
    assert (ac["konu"], ac["taraf_id"], ac["sablon_id"]) == ("haciz:maas:ornek gida", 201, 20), ac
    s.wait_for_selector(sgk + " .dp-adim .dp-is")
    assert s.locator(sgk + " button[data-adim='h-hz-talep']").count() == 0
    s.locator(sb).scroll_into_view_if_needed()
    s.screenshot(path=os.path.join(CIKTI, "dp7_sorgu_haciz.png"))

    # Kesinleşme: borçlunun aşamasına göre adım. Yeni borçlu (tebliğ edildi, kesinleşme günü 10.12.2026) için dosya yeniden alınır.
    EK["borclu"] = True
    s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
    once_d = len(DOSYA_ISI["govdeler"])
    s.click("#cu-dp button:has-text('Yalnız tebligatları al')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > once_d)
    s.wait_for_timeout(400)
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    kb = "#cu-dp .dp-bolum[data-bolum='kesin']"
    s.wait_for_selector(kb + "[open] tbody tr:has-text('YENİ BORÇLU ÜÇ')")
    kr = kb + " tbody tr:has-text('YENİ BORÇLU ÜÇ')"
    assert s.locator(kb + " tbody tr:has-text('LİSTE BORÇLUSU İKİ') button[data-adim]").count() == 0, "kesinleşmiş borçluda adım yok"
    adimlar = s.eval_on_selector_all(kr + " button[data-adim]", "x => x.map(b => b.textContent)")
    assert adimlar == ["İş ata: Kesinleşme tarihi kontrol (10.12.2026)", "İş ata: Mazbata dönüşü kontrol"], adimlar
    once_d = len(DOSYA_ISI["govdeler"])
    s.click(kr + " button:has-text('Kontrol et')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > once_d)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": True, "tebligat": True, "kesinlesme": True}, DOSYA_ISI["govdeler"][-1]
    s.wait_for_timeout(400)
    s.wait_for_selector(kr + " button[data-adim='h-kes-tarih']")
    s.click(kr + " button[data-adim='h-kes-tarih']")
    s.wait_for_selector("#cu-dp .dp-pk")
    assert s.input_value("#cu-dp .dp-pk input[type=date]") == "2026-12-10"
    assert s.input_value("#cu-dp .dp-pk input[type=text]") == "YENİ BORÇLU ÜÇ – Kesinleşme tarihi kontrol (10.12.2026)"
    s.click("#cu-dp .dp-pk button.ana")
    bekle(lambda: [g for u, g in ISLER["postlar"] if u == "is/ac" and g["konu"] == "kesinlesme"])
    ac = [g for u, g in ISLER["postlar"] if u == "is/ac"][-1]
    assert (ac["konu"], ac["taraf_id"], ac["sablon_id"], ac["son_tarih"]) == ("kesinlesme", 202, 5, "2026-12-10"), ac
    s.wait_for_selector(kr + " .dp-adim .dp-is")
    assert s.locator(kr + " button[data-adim]").count() == 0, "zincirde açık işin gerisindeki adım (mazbata) önerilmez"
    # Tamamla: işin sorusu ve şablonun sonuç adları; sonuca göre sıradaki iş aynı kutuda açılır.
    s.click(kr + " .dp-adim .dp-is button:has-text('Tamamla')")
    s.wait_for_selector("#cu-dp .dp-pk")
    kutu = s.inner_text("#cu-dp .dp-pk")
    assert "Kesinleşme günü geldi ve süresinde itiraz edilmedi mi?" in kutu and "İtiraz yok" in kutu and "İtiraz var" in kutu, kutu
    s.click("#cu-dp .dp-pk .dp-cip:has-text('İtiraz yok')")
    s.click("#cu-dp .dp-pk button.ana")
    s.wait_for_selector("#cu-dp .dp-pk .dp-pk-tamam")
    t_id = [x for x in ISLER["liste"] if x["konu"] == "kesinlesme"][0]["id"]
    assert ("is/durum", {"id": t_id, "durum": "tamamla", "sonuc": "olumlu", "not": ""}) in ISLER["postlar"], ISLER["postlar"]
    assert "Sıradaki iş (İtiraz yok): Kesinleştirme talebi gönder" in s.inner_text("#cu-dp .dp-pk")
    assert s.input_value("#cu-dp .dp-pk input[type=date]") == "2026-12-11"
    s.screenshot(path=os.path.join(CIKTI, "dp8_siradaki_is.png"))
    s.click("#cu-dp .dp-pk button.ana")
    bekle(lambda: any(u == "is/oneriden_ac" for u, _ in ISLER["postlar"]))
    assert [g for u, g in ISLER["postlar"] if u == "is/oneriden_ac"][-1] == {"onceki": t_id, "sablon_id": 6, "son_tarih": "2026-12-11", "sorumlu_id": 1}
    s.wait_for_selector(kr + " .dp-is:has-text('Kesinleştirme talebi gönder')")
    assert "Duruma göre sıradaki adım" not in s.inner_text(kr) and s.locator(kr + " button[data-adim]").count() == 0

    # İletişim notu: ödeme sözü (söz günü + tutar) ve görüşülen borçluya bağ.
    nb = "#cu-dp .dp-bolum[data-bolum='notlar']"
    s.click("#cu-dp .dp-atla button[data-atla='notlar']")
    s.wait_for_selector(nb + "[open] .dp-nf")
    s.check(nb + " .dp-nf input[type=checkbox][id$='-odeme']")
    s.wait_for_selector(nb + " .dp-nf input[id$='-odemeTutar']")
    s.fill(nb + " .dp-nf textarea", "5 Aralık'ta ödeyecek.")
    s.fill(nb + " .dp-nf input[list$='-taraflar']", "LİSTE BORÇLUSU İKİ (Borçlu)")
    once_n = len(NOTLAR["postlar"])
    s.click(nb + " .dp-nf button.ana")
    assert "Ödeme sözünün gününü ve tutarını girin." in s.inner_text(nb + " .dp-nf-hata") and len(NOTLAR["postlar"]) == once_n
    s.fill(nb + " .dp-nf input[id$='-odemeGun']", "2026-12-05")
    s.fill(nb + " .dp-nf input[id$='-odemeTutar']", "5.000")
    s.click(nb + " .dp-nf button.ana")
    bekle(lambda: len(NOTLAR["postlar"]) > once_n)
    son = NOTLAR["postlar"][-1]
    assert son["odeme"] == {"tarih": "2026-12-05", "tutar": "5.000"} and son["taraf_id"] == 201 and "is" not in son, son
    s.wait_for_selector(nb + " tbody tr:first-child:has-text('Söz: 5.000,00 TL · 05.12.2026')")
    assert s.locator(nb + " .dp-nf input[type=checkbox]:checked").count() == 0, "kayıttan sonra form boşalır"
    s.locator(nb).scroll_into_view_if_needed()
    s.screenshot(path=os.path.join(CIKTI, "dp9_odeme_sozu.png"))

    # PDF: Ne oldu sekmesinde "Ne oldu PDF" ve "Nedir + Ne oldu PDF"; Nedir'de de. İstek UYAP'a değil, kendi sunucumuza.
    assert s.locator("#cu-dp .dp-atla button[data-pdf='oldu']").count() == 1 and s.locator("#cu-dp .dp-atla button[data-pdf='ikisi']").count() == 1
    with s.expect_download() as indirme:
        s.click("#cu-dp .dp-atla button[data-pdf='ikisi']")
    assert indirme.value.suggested_filename == "Manisa 2. İcra Dairesi 2024-2210 Nedir ve Ne oldu.pdf", indirme.value.suggested_filename
    m = PDF_MODELLER[-1]
    with open(os.path.join(CIKTI, "pdf_model.json"), "w", encoding="utf-8") as f:
        json.dump(m, f, ensure_ascii=False, indent=1)
    assert m["baslik"] == "2024/2210 · Manisa 2. İcra Dairesi" and m["dosya_adi"] == "Manisa 2. İcra Dairesi 2024-2210 Nedir ve Ne oldu", m["baslik"]
    bl = m["bloklar"]
    basliklar = [(b["t"], b["m"]) for b in bl if b["t"] in ("h1", "h2")]
    assert basliklar[0] == ("h1", "Nedir") and ("h1", "Ne oldu") in basliklar, basliklar
    for h in ["Dosya bilgileri", "Kesinleşme", "Sorgu sonuçları", "Haciz", "Tahsilatlar", "İletişim notları"]:
        assert ("h2", h) in basliklar, (h, basliklar)
    duz = json.dumps(bl, ensure_ascii=False)
    for yok in ["Notu kaydet", "İş ata:", "Kontrol et", "Haciz talebi gönder", "süz", "Nedir + Ne oldu PDF", "Yeni iletişim notu"]:
        assert yok not in duz, yok
    for var in ["İlamsız Takip", "5 Aralık'ta ödeyecek.", "Söz: 5.000,00 TL · 05.12.2026", "ÖRNEK GIDA LTD.", "Gönderilmedi", "1.500,00 TL", "Maaş haczi: işverenler (2)", "son prim dönemi 2026/10"]:
        assert var in duz, var
    sorgu_t = next(b for b in bl if b["t"] == "tablo" and "Haciz talebi" in b["b"])
    assert sorgu_t["b"][:4] == ["Borçlu", "Sorgu", "Zaman", "Sonuç"], sorgu_t["b"]
    kv = next(b for b in bl if b["t"] == "kv")
    assert all(len(x) == 2 for x in kv["s"]), kv
    s.click("#cu-dp .dp-sekmeler button[data-dp='nedir']")
    s.wait_for_selector("#cu-dp .dp-pdf button[data-pdf='nedir']")
    with s.expect_download() as indirme:
        s.click("#cu-dp .dp-pdf button[data-pdf='nedir']")
    assert indirme.value.suggested_filename.endswith("2024-2210 Nedir.pdf")
    assert [b["m"] for b in PDF_MODELLER[-1]["bloklar"] if b["t"] == "h1"] == ["Nedir"]
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    s.wait_for_selector("#cu-dp .dp-atla")

    # Maaş haczi gönderimi: Haciz kartındaki düğme Ne yapılacak'taki plan kutusunu açar; onaysız istek yok; taraf ekleme ayrı işaret.
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='haciz'][open] .hz-maas")
    assert s.locator("#cu-dp .hz-maas[data-durum='gonderildi'] button[data-haciz-gonder]").count() == 0, "gitmiş işverene gönder düğmesi yok"
    s.click("#cu-dp .hz-maas[data-durum='gonderilmedi'] button[data-haciz-gonder='maas']")
    s.wait_for_selector("#cu-dp [data-bolum='maas'] .dp-maas-plan")
    assert s.eval_on_selector("#cu-dp .dp-sekmeler button.on", "b => b.getAttribute('data-dp')") == "yapilacak"
    plan = s.inner_text("#cu-dp [data-bolum='maas'] .dp-maas-plan")
    for parca in ["UYAP'a 6 istek + e-imza (girişteki PIN", "e-barobirlik kart", "440 TL", "yeniden eklenmez", "adres: e-tebligat, yoksa MERSİS"]:
        assert parca in plan, (parca, plan)
    once_d = len(DOSYA_ISI["govdeler"])
    assert not s.is_checked("#dp-maas-ekle"), "taraf ekleme varsayılan kapalı"
    s.check("#dp-maas-ekle")
    s.wait_for_selector("#cu-dp [data-bolum='maas'] .dp-maas-plan :text('en çok 10 istek')")
    assert len(DOSYA_ISI["govdeler"]) == once_d, "plan kutusunda istek gitmez"
    s.screenshot(path=os.path.join(CIKTI, "dp10_maas_plan.png"))
    s.click("#cu-dp [data-bolum='maas'] button[data-maas-onay='ornek gida']")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > once_d)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "maas_haczi": {"bag": 201, "isveren": "ornek gida", "taraf_ekle": True}}, DOSYA_ISI["govdeler"][-1]
    s.wait_for_timeout(500)

    # Görev çubuğu: pencere ayrı düğme olarak küçülür ve geri gelir (gorevcubugu.js yerine kayıt tutan sahte CU).
    s.evaluate("window.CU = { gorev: { ayarla: function(l, k) { window.__gorevler = l.map(function(x) { return Object.assign({}, x); }); } } }")
    s.click("#cu-dp .dp-kucult")
    s.wait_for_function("() => !document.querySelector('#cu-dp')")
    g = s.evaluate("window.__gorevler.map(x => [x.kimlik, x.ad, x.on, x.kucuk])")
    assert g == [["icra", "İcra Takip Süreçleri", True, False], ["icra-dp", "Dosya 2024/2210", False, True]], g
    s.evaluate("window.__gorevler.find(x => x.kimlik === 'icra-dp').tikla()")
    s.wait_for_selector("#cu-dp .dp-bolum")
    g = s.evaluate("window.__gorevler.map(x => [x.kimlik, x.on])")
    assert g == [["icra", False], ["icra-dp", True]], g
    s.wait_for_selector("#cu-dp .dp-serit")

    # Karşıtlık: pencerenin öğeleri, bütün temalarda.
    s.click("#cu-dp .dp-sekmeler button[data-dp='nedir']")
    s.wait_for_selector("#cu-dp [data-bolum='taraflar']")
    dusuk = []
    for sekme in ["nedir", "oldu", "yapilacak"]:
        s.click("#cu-dp .dp-sekmeler button[data-dp='%s']" % sekme)
        s.wait_for_timeout(100)
        for tema in ["armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "uyap", "koyu"]:
            s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
            s.wait_for_timeout(40)
            for secici in ["#cu-dp .dp-baslik h2", "#cu-dp .dp-baslik .alt", "#cu-dp .dp-baslik .sg-hap", "#cu-dp .dp-sekmeler button", "#cu-dp .dp-kart h3",
                           "#cu-dp .dp-kart .sat span", "#cu-dp .dp-kart .sat b", "#cu-dp .dp-not", "#cu-dp table.dp-tablo th button", "#cu-dp table.dp-tablo td",
                           "#cu-dp .dp-sayi", "#cu-dp .dp-farkli", "#cu-dp .dp-adres .alt", "#cu-dp .dp-bolum summary .ad", "#cu-dp .dp-bolum summary .ozet",
                           "#cu-dp .dp-bolum summary .sg-hap", "#cu-dp .dp-atla button", "#cu-dp .dp-nf-alan span", "#cu-dp .dp-nf input", "#cu-dp .dp-nf textarea",
                           "#cu-dp .dp-serit b", "#cu-dp .dp-is b", "#cu-dp .dp-is-bilgi", "#cu-dp .dp-serit button:not(.ana)", "#cu-dp .dp-adim .dp-not",
                           "#cu-dp td .sg-hap", "#cu-dp .dp-adim-sec", "#cu-dp .dp-nf-sec span", "#cu-dp .hz-maas .alt", "#cu-dp .hz-maas-durum", "#cu-dp .hz-maas .hz-kart-bas b",
                           "#cu-dp .hz-maas .sg-hap", "#cu-dp .dp-maas-isv b"]:
                dusuk += [(sekme, tema, secici, round(o["oran"], 2), o["metin"]) for o in s.evaluate(KARSITLIK, secici) if o["oran"] < 4.5]
    s.evaluate("document.documentElement.setAttribute('data-cu-tema', 'armonia')")
    assert not dusuk, dusuk
    # Esc pencereyi kapatır; panel açık kalır.
    s.keyboard.press("Escape")
    s.wait_for_function("() => !document.querySelector('#cu-dp')")
    assert s.locator("#cu-icra .i-panel").count() == 1
    # İş Listesi'ndeki "Dosya penceresi" düğmesi: window.__cuDosyaPenceresi(dosya kimliği).
    s.evaluate("window.__cuDosyaPenceresi(2)")
    s.wait_for_selector("#cu-dp .dp-sekmeler button.on[data-dp='nedir']")
    s.keyboard.press("Escape")
    s.wait_for_function("() => !document.querySelector('#cu-dp')")
    s.set_viewport_size({"width": 1700, "height": 900})

    s.click("#cu-icra table.hz tbody.tik:nth-of-type(1) td[data-s='konu']")
    s.wait_for_selector("#cu-icra .i-panel .hz-kart")

    # Karşıtlık: yeni öğeler, bütün temalarda (yazı / ilk saydam olmayan zemin; eşik 4.5). Seçili dosya grubu dahil.
    en_dusuk = {}
    for tema in ["armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "uyap", "koyu"]:
        s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
        s.wait_for_timeout(60)
        for secici in ["#cu-icra .hz-adim.iyi", "#cu-icra .hz-adim.kritik", "#cu-icra .hz-adim.bekle", "#cu-icra .hz-adim.uyari", "#cu-icra .hz-istek",
                       "#cu-icra table.hz .sg-hap", "#cu-icra table.hz td.tekrar", "#cu-icra .sg-alt .i-d.on",
                       "#cu-icra .sg-alt .i-d:not(.on)", "#cu-icra .sg-alt .i-d small", "#cu-icra .sg-kume .i-d.on", "#cu-icra .sg-kume .i-d:not(.on)",
                       "#cu-icra .i-asama .n", "#cu-icra .i-asama .t", "#cu-icra .i-secim .alt", "#cu-icra .i-is-etiket", "#cu-icra .hz-secim .i-dl-sayi",
                       "#cu-icra table.hz .hz-kirp", "#cu-icra .i-panel .hz-kart .sat span", "#cu-icra .i-panel .hz-kart .sat b", "#cu-icra .i-panel .hz-kart-bas b",
                       "#cu-icra .i-panel .hz-kart .sg-hap", "#cu-icra .i-panel .hz-alt-baslik", "#cu-icra .hz-siralar td", "#cu-icra .hz-siralar th button",
                       "#cu-icra .hz-sira-ozet", "#cu-icra .i-panel .hz-evraklar li", "#cu-icra .i-panel .hz-tebler .hz-muhatap",
                       "#cu-icra .i-panel .hz-tebler .hz-adim", "#cu-icra .i-panel .hz-tebler .alt", "#cu-icra .i-panel .hz-katli summary", "#cu-icra .i-panel .hz-gerekce", "#cu-icra .i-panel .p-ic > .alt"]:
            for o in s.evaluate(KARSITLIK, secici):
                anahtar = secici.replace("#cu-icra ", "")
                if o["oran"] < en_dusuk.get(anahtar, (99, ""))[0]:
                    en_dusuk[anahtar] = (round(o["oran"], 2), tema + ": " + o["metin"])
        if tema in ("koyu", "gunes"):
            s.screenshot(path=os.path.join(CIKTI, "hz7_tema_%s.png" % tema))
    for k, v in en_dusuk.items():
        print("  en düşük karşıtlık %-34s %5.2f  (%s)" % (k, v[0], v[1]))
    dusuk = {k: v for k, v in en_dusuk.items() if v[0] < 4.5}
    assert not dusuk, "karşıtlık 4.5'in altında: %s" % dusuk
    s.evaluate("document.documentElement.setAttribute('data-cu-tema', 'armonia')")
    # Bekleyen süreler görünümü kendi süzgecini korur (açılış süzgeci kaldırılmıştı).
    s.click("#cu-icra .sg-alt button[data-gorunum='bekleyen']")
    s.wait_for_function("() => document.querySelector('#cu-icra .sg-alt button[data-gorunum=bekleyen]').getAttribute('aria-selected') === 'true'")
    bekle(lambda: LISTE_SORGULARI[-1].get("gorunum") == "bekleyen")
    assert not LISTE_SORGULARI[-1].get("grup"), LISTE_SORGULARI[-1]

    # 5) "Haciz konabilir": satır = sorguda bulunan varlık. Açılışta yalnız iş çıkaranlar (haciz konabilir + yeniden haciz).
    s.click("#cu-icra .i-panel .p-kapat") if s.locator("#cu-icra .i-panel .p-kapat").count() else None
    s.click("#cu-icra .sg-alt button[data-gorunum='varlik']")
    bekle(lambda: LISTE_SORGULARI[-1].get("gorunum") == "varlik")
    assert LISTE_SORGULARI[-1].get("grup") == VAR_ACILIS, LISTE_SORGULARI[-1]
    s.wait_for_function("() => document.querySelectorAll('#cu-icra table.hz thead button').length === 14")
    basliklar = s.eval_on_selector_all("#cu-icra table.hz thead button", "x => x.map(b => b.querySelector('span').textContent)")
    assert basliklar == ["İcra Dairesi", "Dosya No", "Borçlu", "Tür", "Varlık", "Neden / son adım", "Durum", "Son gün", "Sıra", "Uyarı", "Önceki sorguya göre", "Sorgu günü",
                         "Haciz günü", "Alacaklı"], basliklar
    govde_sayisi(2)
    assert s.locator("#cu-icra table.hz tbody.tik tr").count() == 3
    kartlar = s.eval_on_selector_all("#cu-icra .i-asama", "x => x.map(b => [b.getAttribute('data-grup'), b.querySelector('.n').textContent, b.querySelector('.t').textContent])")
    assert kartlar == [["konabilir", "2", "Haciz konabilir"], ["yeniden", "1", "Yeniden haciz"], ["belirsiz", "1", "Belirsiz"], ["surecte", "1", "Süreçte"],
                       ["hacizli", "1", "Hacizli"], ["uzere", "0", "Düşmek üzere"], ["yok", "0", "Sorguda yok"]], kartlar
    satirlar = s.eval_on_selector_all("#cu-icra table.hz tbody.tik tr", """x => x.map(tr => {
        const h = k => tr.querySelector("td[data-s='" + k + "']");
        return [h('konu').textContent, h('grup').textContent, h('degisim').textContent, h('uyari').textContent,
                (h('neden').querySelector('.hz-adim') || {className: ''}).className.split(' ').pop()];
    })""")
    assert satirlar == [["34 YNI 001", "Haciz konabilir", "Yeni çıktı", "—", ""],
                        ["06 XYZ 789", "Yeniden haciz", "Haczimiz kayboldu", "Önceki sorgudaki haczimiz yok", "kritik"],
                        ["D BANKASI A.Ş.", "Haciz konabilir", "İlk sorgu", "—", ""]], satirlar
    assert "Satır: sorguda bulunan varlık." in s.inner_text("#cu-icra .hz-secim")
    assert "ihbarname" in s.get_attribute("#cu-icra .i-asama[data-grup='konabilir']", "title")
    s.screenshot(path=os.path.join(CIKTI, "hz8_haciz_konabilir.png"))
    # Karta basınca yalnız o grup; yeniden basınca açılış süzgecine dönülür.
    s.click("#cu-icra .i-asama[data-grup='hacizli']")
    bekle(lambda: LISTE_SORGULARI[-1].get("grup") == "hacizli")
    govde_sayisi(1)
    satir_h = s.eval_on_selector("#cu-icra table.hz tbody.tik tr", "tr => ['konu', 'hsira', 'son_gun', 'haciz'].map(k => tr.querySelector(\"td[data-s='\" + k + \"']\").textContent)")
    assert satir_h == ["35 TST 001", "2.", "12.03.2027", "12.03.2026"], satir_h
    s.click("#cu-icra .i-asama[data-grup='hacizli']")
    bekle(lambda: LISTE_SORGULARI[-1].get("grup") == VAR_ACILIS)
    govde_sayisi(2)
    # "Haciz durumu…" bu görünümde de süzgeçteki satırların dosyalarına işler.
    s.click("#cu-icra button[data-is='haciz']")
    bekle(lambda: KIMLIK_SORGULARI and KIMLIK_SORGULARI[-1].get("gorunum") == "varlik")
    s.wait_for_selector("#cu-icra .teb-plan")
    # Karşıtlık: görünümün hücreleri ve kartları, bütün temalarda (bütün gruplar görünsün diye süzgeç kaldırılır).
    s.click("#cu-icra .hz-suzgec .i-dahasi")
    bekle(lambda: not LISTE_SORGULARI[-1].get("grup") and LISTE_SORGULARI[-1].get("gorunum") == "varlik")
    govde_sayisi(2)
    en_dusuk = {}
    for tema in ["armonia", "gul", "okyanus", "lavanta", "gunbatimi", "gunes", "grafit", "uyap", "koyu"]:
        s.evaluate("(t) => document.documentElement.setAttribute('data-cu-tema', t)", tema)
        s.wait_for_timeout(60)
        for secici in ["#cu-icra table.hz .hz-adim.iyi", "#cu-icra table.hz .hz-adim.kritik", "#cu-icra table.hz .hz-adim.bekle", "#cu-icra table.hz .hz-adim.uyari",
                       "#cu-icra table.hz .sg-hap", "#cu-icra table.hz .hz-kirp", "#cu-icra table.hz td.tekrar", "#cu-icra .i-asama .n", "#cu-icra .i-asama .t",
                       "#cu-icra .sg-alt .i-d.on", "#cu-icra .hz-secim .alt"]:
            for o in s.evaluate(KARSITLIK, secici):
                anahtar = secici.replace("#cu-icra ", "")
                if o["oran"] < en_dusuk.get(anahtar, (99, ""))[0]:
                    en_dusuk[anahtar] = (round(o["oran"], 2), tema + ": " + o["metin"])
        if tema == "koyu":
            s.screenshot(path=os.path.join(CIKTI, "hz9_haciz_konabilir_koyu.png"))
    dusuk = {k: v for k, v in en_dusuk.items() if v[0] < 4.5}
    assert not dusuk, "Haciz konabilir: karşıtlık 4.5'in altında: %s" % dusuk
    assert len(en_dusuk) >= 9, en_dusuk
    s.evaluate("document.documentElement.setAttribute('data-cu-tema', 'armonia')")
    # Banka haczi (01.12.2026): olumlu banka sorgusu → "Bankalara haciz gönder…" → plan kutusu (haciz gitmemiş banka
    # işaretli, programdan gönderilen işaretsiz, adı tanınmayan seçilemez; 02.12.2026: seçim UYAP kimliğiyle değil banka adının anahtarıyla) → "Önizle" doğru gövdeyi gönderir.
    BANKA["v"] = True
    s.evaluate("window.__cuDosyaPenceresi(2)")
    s.wait_for_selector("#cu-dp .dp-sekmeler")
    s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
    s.wait_for_selector("#cu-dp [data-bolum='yapilacaklar'] button:has-text('Bankalara haciz gönder')")
    s.click("#cu-dp [data-bolum='yapilacaklar'] button:has-text('Bankalara haciz gönder')")
    s.wait_for_selector("#cu-dp .dp-bolum[data-bolum='sorgu'][open] .dp-banka-plan")
    plan = "#cu-dp .dp-banka-plan"
    satirlar = s.eval_on_selector_all(plan + " .dp-banka-satir", "l => l.map(x => [x.querySelector('input').checked, x.querySelector('input').disabled, x.innerText.replace(/\s+/g, ' ')])")
    print("BANKA PLANI:", satirlar)
    assert [x[:2] for x in satirlar] == [[True, False], [False, False], [False, True]], satirlar
    assert "Haciz gitmemiş" in satirlar[0][2] and "Programdan gönderildi 29.11.2026" in satirlar[1][2] and "Banka adı tanınmadı" in satirlar[2][2], satirlar
    pm = s.inner_text(plan)
    assert "1 banka · masraf yaklaşık 28,70 TL" in pm and "UYAP'a 6 istek + e-imza" in pm and "E-imzala ve gönder (1 banka)" in pm, pm
    s.screenshot(path=os.path.join(CIKTI, "dp12_banka_plani.png"))
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(plan + " button:has-text('Önizle')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "banka_haczi": {"bag": 201, "anahtarlar": ["ziraat"], "onizleme": True}}, DOSYA_ISI["govdeler"][-1]
    # Akbank da seçilince sayı ve masraf güncellenir.
    s.locator(plan + " .dp-banka-satir").nth(1).locator("input").check()
    s.wait_for_selector(plan + " button:has-text('E-imzala ve gönder (2 banka)')")
    assert "masraf yaklaşık 57,40 TL" in s.inner_text(plan)
    s.click(plan + " button:has-text('Vazgeç')")
    # Talep gönder (01.12.2026): türleri al → Genel → "Dosya Hesabı" formu → sepet → Önizle; desteklenmeyen tür "UYAP'ta aç".
    s.click("#cu-dp .dp-sekmeler button[data-dp='yapilacak']")
    tk = "#cu-dp [data-bolum='talep']"
    s.wait_for_selector(tk + " button:has-text('Talep türlerini UYAP')")
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(tk + " button:has-text('Talep türlerini UYAP')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "talep_turleri": True}, DOSYA_ISI["govdeler"][-1]
    s.wait_for_selector(tk + " .dp-talep-liste")
    assert "Genel (2)" in s.inner_text(tk + " .i-seg") and "Haciz (2)" in s.inner_text(tk + " .i-seg")
    s.click(tk + " .i-seg button:has-text('Haciz')")
    assert s.locator(tk + " .dp-talep-satir:has-text('Araç Haczi') button:has-text('UYAP')").count() == 1
    assert s.locator(tk + " .dp-talep-satir:has-text('Banka Haczi') button:has-text('Bankalara haciz')").count() == 1
    s.click(tk + " .i-seg button:has-text('Genel')")
    s.click(tk + " .dp-talep-satir:has-text('Dosya Hesabı') button:has-text('Sepete ekle')")
    s.fill(tk + " .dp-talep-form textarea", "Dosya hesabının yapılmasını talep ederim.")
    s.click(tk + " .dp-talep-form button:has-text('Sepete ekle')")
    s.wait_for_selector(tk + " .dp-talep-sepet")
    # Kapanma nedeni seçmeden eklenmez; seçince eklenir.
    s.click(tk + " .dp-talep-satir:has-text('Dosyanın Kapatılması') button:has-text('Sepete ekle')")
    s.click(tk + " .dp-talep-form button:has-text('Sepete ekle')")
    assert s.locator(tk + " .dp-talep-form").count() == 1, "seçim yapılmadan sepete girmez"
    s.select_option(tk + " .dp-talep-form select", index=1)
    s.click(tk + " .dp-talep-form button:has-text('Sepete ekle')")
    sepet = s.inner_text(tk + " .dp-talep-sepet")
    assert "Sepet · Genel talepleri (2)" in sepet and "Masrafsız" in sepet and "E-imzala ve gönder (2 talep)" in sepet, sepet
    s.screenshot(path=os.path.join(CIKTI, "dp13_talep_sepeti.png"))
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(tk + " .dp-talep-sepet button:has-text('Önizle')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "talep": {"bag": 201, "grup": "2", "onizleme": True, "satirlar": [
        {"kod": 13, "aciklama": "Dosya hesabının yapılmasını talep ederim."}, {"kod": 26, "secim": {"value": 7, "name": "Haricen Tahsil"}}]}}, DOSYA_ISI["govdeler"][-1]
    # Ödeme: mahkemenin kaydettiği kalemler → seç → öde.
    ok = "#cu-dp [data-bolum='odeme']"
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(ok + " button:has-text('Mahkemenin kaydettiği')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "odeme_listesi": True}
    s.wait_for_selector(ok + " .dp-odeme-satir")
    assert s.locator(ok + " .dp-odeme-satir").count() == 2 and "Masraf: Tebligat Gideri" in s.inner_text(ok)
    s.locator(ok + " .dp-odeme-satir").first.locator("input").check()
    s.wait_for_selector(ok + " button:has-text('e-Barobirlik kartla öde (100,50 TL)')")
    s.screenshot(path=os.path.join(CIKTI, "dp14_odeme.png"))
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(ok + " button:has-text('e-Barobirlik kartla öde')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "odeme": {"kayitlar": [11], "tutar": 100.5}}, DOSYA_ISI["govdeler"][-1]
    assert s.locator(ok + " button:has-text('UYAP')").count() >= 1, "genel ödeme: UYAP'ta aç"
    # Belge penceresi (02.12.2026): banka talebi işinin adına tıklayınca sağda pencere açılır (Talep | Tensip); talep
    # kayıtlı: UYAP'a gitmez. Tensip sekmesi kayıtlı değilse tek dosya işini `belge` ile başlatır; kabul + "İşi tamamla".
    ISLER["liste"].insert(0, gorev(300, "Banka haczi talebi kontrol", konu="haciz:banka", sablon_id=20))
    s.click("#cu-dp .dp-kapat")
    s.wait_for_selector("#cu-dp", state="detached")
    s.click("#cu-icra .i-panel .i-dp-ac")
    ib = "#cu-dp .dp-serit .dp-is[data-is='300']"
    bp = "#cu-belge-pencere"
    s.wait_for_selector(ib + " .dp-is-belge")
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(ib + " .dp-is-belge")
    s.wait_for_selector(bp + " .bp-govde iframe")
    assert BELGE_SORGULARI[-1] == {"dosya": "2", "kalem": "banka"}, BELGE_SORGULARI
    assert len(DOSYA_ISI["govdeler"]) == onceki, "kayıtlı belge: UYAP işi başlamaz"
    assert s.eval_on_selector_all(bp + " .bp-sekme", "x => x.map(b => b.textContent + (b.classList.contains('on') ? '*' : ''))") == ["Talep*", "Tensip"]
    assert "Avukat Portal Haciz Talebi · evrak 10" in s.inner_text(bp + " .bp-bilgi")
    s.wait_for_timeout(350)   # açılış kayması (200 ms) bitsin
    yer = s.eval_on_selector(bp, "el => { const r = el.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.right), innerWidth]; }")
    assert yer[1] == yer[2] and yer[0] >= yer[2] // 2 - 1, yer
    s.click(bp + " .bp-sekme:has-text('Tensip')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "belge": {"kalem": "banka", "tensip": True}}, DOSYA_ISI["govdeler"][-1]
    s.wait_for_selector(bp + " .bp-karar")
    ust = " ".join(s.inner_text(bp + " .bp-ust").split())
    assert "Karar: Kabul" in ust and "İşi tamamla" in ust and "Tensip Zaptı · evrak 11" in ust, ust
    s.wait_for_selector(bp + " .bp-govde iframe")
    s.screenshot(path=os.path.join(CIKTI, "dp15_belge_penceresi.png"))
    s.click(bp + " .bp-d:has-text('Büyüt')")
    assert s.eval_on_selector(bp, "el => el.classList.contains('buyuk') && Math.round(el.getBoundingClientRect().left) === 0")
    s.screenshot(path=os.path.join(CIKTI, "dp16_belge_buyuk.png"))
    s.click(bp + " .bp-d:has-text('Küçült')")
    n = len(BELGE_SORGULARI)
    s.click(bp + " .bp-sekme:has-text('Talep')")
    s.wait_for_selector(bp + " .bp-govde iframe")
    assert len(BELGE_SORGULARI) == n, "açılmış sekmenin durumu korunur"
    s.keyboard.press("Escape")
    s.wait_for_selector(bp, state="detached")
    assert s.locator("#cu-dp").count() == 1, "Esc yalnız belge penceresini kapatır"
    # Ne oldu → Belgeler: kayıtlı evrak listesi; satıra tıklayınca belge penceresi; "Evrak listesini UYAP'tan al".
    s.click("#cu-dp .dp-sekmeler button[data-dp='oldu']")
    bl = "#cu-dp .dp-bolum[data-bolum='belgeler']"
    s.wait_for_selector(bl)
    assert "2 evrak" in s.inner_text(bl + " summary") and "1 büroda" in s.inner_text(bl + " summary"), s.inner_text(bl + " summary")
    s.click(bl + " summary")
    s.wait_for_selector(bl + "[open] table.dp-tablo tbody tr")
    assert s.eval_on_selector_all(bl + " thead th button", "x => x.map(b => b.textContent.replace(/ [▲▼]$/, ''))") == ["Tarih", "Tür", "Açıklama", "Gönderen", "Ek", "Büroda"]
    s.screenshot(path=os.path.join(CIKTI, "dp17_belgeler.png"))
    s.click(bl + " tbody tr:has-text('Tensip Zaptı')")
    s.wait_for_selector(bp + " .bp-govde iframe")
    assert BELGE_SORGULARI[-1] == {"dosya": "2", "evrak": "11"} and s.inner_text(bp + " .bp-ad") == "Tensip Zaptı", BELGE_SORGULARI[-1]
    s.click(bp + " .bp-kapat")
    s.wait_for_selector(bp, state="detached")
    once = BELGE["liste_sorgu"]
    onceki = len(DOSYA_ISI["govdeler"])
    s.click(bl + " button:has-text('Evrak listesini UYAP')")
    bekle(lambda: len(DOSYA_ISI["govdeler"]) > onceki)
    assert DOSYA_ISI["govdeler"][-1] == {"dosya": 2, "taraf": False, "tebligat": False, "belge": {"liste": True}}, DOSYA_ISI["govdeler"][-1]
    bekle(lambda: BELGE["liste_sorgu"] > once)
    assert not hatalar, hatalar
    b.close()
print("MOBİL ÖLÇÜM:", MOBIL_OLCUM)
print("Haciz sekmesi tarayıcı denemesi geçti: %d liste isteği, %d kimlik isteği, %d tahmin, %d başlatma, %d dosya isteği, %d kart ayrıntısı"
      % (len(LISTE_SORGULARI), len(KIMLIK_SORGULARI), len(TAHMINLER), len(TARAMALAR), len(DOSYA_ISTEKLERI), len(KART_ISTEKLERI)))
