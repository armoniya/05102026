//! Haciz sekmesi (29.11.2026; plan `Desktop\süreçler\haciz talebi takibi.md`, 4. aşama): kayıtlı haciz zincirlerinin
//! (`haciz_zincir`; `icra_haciz_kayit` hesaplar) listesi. **UYAP'a istek atmaz**; yalnız büro veritabanını okur.
//!
//! Satır bir talep kalemi ya da talebe bağlanamayan işlemdir (zincir); adımları yan yana durur:
//! Talep / karar → İşlem → Sonuç. Aynı talep kalemindeki plakalar / parseller / bankalar aynı satırdadır ("Konu").
//! Talep ile karar tek sütundadır: gerçek veride zincirlerin %98'i talepsizdir (dairenin işlemi ya da eski tür talebin
//! işlemi); iki ayrı sütun boş kalıyor, tablo ekrana sığmıyordu.
//!
//! Üç görünüm (`gorunum`; üçüncüsü `varlik` = "Haciz konabilir": satırı sorguda bulunan varlıktır, [`crate::icra_haciz_varlik`]):
//!   • `tumu`: bütün zincirler. Durum grupları ([`GRUPLAR`]): karar bekleniyor · sonuç bekleniyor (işlem, tebligat ya da
//!     cevap) · reddedildi (ya da tapu şerhi işleyemedi) · haciz uygulandı · düşmek üzere · haciz düşmüş · belge okunmadı ·
//!     kaldırıldı · eski tür talep. Kart adları kısadır: 1366 piksel genişlikte dokuz kart yan yana sığmalıdır.
//!   • `bekleyen` ("Bekleyen süreler"; kullanıcı kararı 29.11.2026: "süresi beklenen işler gözünün önünde dursun,
//!     kontrol edebilsin ve toplu kontrol yaptırabilsin"): kararı, işlemi, tebligat çıkışı ya da cevabı beklenen
//!     zincirler ve düşmesine [`UZERE_GUN`] günden az kalan hacizler. Gruplar ([`BEK_GRUPLAR`]): süresi geçti · süresi
//!     içinde · haciz düşmek üzere · süre kesin değil · eski bekleyiş (başlangıcı [`ESKI_BEKLEYIS_GUN`] günden eski
//!     gecikmeler: çoğu yıllar önceki yanıtsız yazılardır; arayüz açılışta bunları göstermez).
//!
//! Haczin son günü: araç, taşınmaz ve taşınırda haciz gününün bir yıl sonrası (o gün dahil; `sorgu_varlik` ile aynı
//! kural). Haciz günü okunan belgeden gelir; taşınmazda belge okunmadıysa tapu cevabının günü YAKLAŞIK değer olarak
//! kullanılır ve "≈" ile işaretlenir. Satış istenmişse haciz düşmez: o bilgi Satış sekmesiyle gelecek.
//!
//! Kapsam: alacaklı vekili olduğumuz açık icra dosyaları (Sorgu ile aynı taban; `icra_sorgu_liste::dosya_kapsami`).
//! Takibi kesinleşmemiş / durmuş / pasif dosyanın zincirleri de GÖRÜNÜR (kullanıcı kararı 29.11.2026); o dosyalara
//! "Haciz durumu…" işi istek atmaz (`istek` alanı nedenini taşır).
//!
//! Uçlar: GET `/__cu__/veri/haciz_listesi?gorunum=tumu|bekleyen|varlik&<süzgeçler>&sirala=&yon=&sayfa=&boyut=`,
//!        GET `/__cu__/veri/haciz_dosya_kimlikleri?gorunum=…&<süzgeçler>` (süzgeçteki satırların dosyaları),
//!        GET `/__cu__/veri/haciz_dosya?dosya=<kimlik>` (dosya kartı: dosyanın bütün adımları, ayrıntısıyla).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Months, NaiveDate};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_api::{haric_listesi, metin_uyar, secenek_sinirli, AYRAC, SECENEK_SINIRI};
use crate::icra_dosyalar::{tr_sira_anahtari, AYLAR};
use crate::icra_sorgu_liste::{kume_bul, Disi, KUMELER, UYGUN};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Düşmesine bu kadar gün ve daha az kalan haciz "düşmek üzere" sayılır (kullanıcı kararı 29.11.2026: 60 gün).
pub const UZERE_GUN: i64 = 60;
/// Başlangıcı bu kadar günden eski olan gecikmiş bekleyiş "eski bekleyiş"tir.
pub const ESKI_BEKLEYIS_GUN: i64 = 60;

/// "Tümü" görünümünün durum grupları: (kod, ad, renk tonu). Sıra kartların sırasıdır.
pub const GRUPLAR: [(&str, &str, &str); 10] = [
    ("karar", "Karar bekleniyor", "bilgi"),
    ("islem", "Sonuç bekleniyor", "mor"),
    ("red", "Reddedildi", "kritik"),
    ("var", "Haciz uygulandı", "iyi"),
    ("uzere", "Düşmek üzere", "uyari"),
    ("dustu", "Haciz düşmüş", "kritik"),
    // Aynı araca / taşınmaza sonra yeniden haciz konmuş: eski haczin düşmesi önemli değil (kullanıcı kararı 29.11.2026).
    ("yenilendi", "Yenilendi", "notr"),
    ("okunmadi", "Belge okunmadı", "notr"),
    ("kaldirildi", "Kaldırıldı", "notr"),
    ("talep", "Eski tür talep", "notr"),
];

/// "Bekleyen süreler" görünümünün grupları.
pub const BEK_GRUPLAR: [(&str, &str, &str); 5] = [
    ("gecikti", "Süresi geçti", "kritik"),
    ("surede", "Süresi içinde", "bilgi"),
    ("dusme", "Haciz düşmek üzere", "uyari"),
    ("belirsiz", "Süre kesin değil", "notr"),
    ("eski", "Eski kayıt", "notr"),
];

/// Tür grupları (araç çubuğundaki düğmeler): (kod, ad).
pub const TUR_GRUPLARI: [(&str, &str); 5] = [("arac", "Araç"), ("tasinmaz", "Taşınmaz"), ("banka", "Banka"), ("maas", "Maaş / SGK"), ("diger", "Diğer")];

/// Kalemin (haciz türünün) adı.
pub fn tur_adi(kalem: &str) -> &'static str {
    match kalem {
        "arac" => "Araç",
        "tasinmaz" => "Taşınmaz",
        "banka" => "Banka",
        "maas" => "Maaş",
        "alacak" => "Dosya alacağı",
        "sgk" => "SGK",
        "posta_ceki" => "Posta çeki",
        "tasinir" => "Taşınır",
        "ihbarname_89_2" => "89/2 ihbarnamesi",
        "genel" => "Genel talep",
        _ => "Diğer",
    }
}

/// Kalemin tür grubu ([`TUR_GRUPLARI`]).
pub fn tur_grubu(kalem: &str) -> &'static str {
    match kalem {
        "arac" => "arac",
        "tasinmaz" => "tasinmaz",
        "banka" | "ihbarname_89_2" => "banka",
        "maas" | "sgk" => "maas",
        _ => "diger",
    }
}

/// Görünüme özgü sütun.
#[derive(Debug, Clone, Copy)]
pub struct Sutun {
    pub k: &'static str,
    pub ad: &'static str,
    /// Değerleri sınırlı bir kümeden: süzgeç listeden seçilir.
    pub kodlu: bool,
    /// Sayı ya da tarih (sıralama sayısal).
    pub sayi: bool,
    pub tarih: bool,
    /// Uzun metin (geniş sütun).
    pub genis: bool,
}

pub(crate) const fn genis(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: false, tarih: false, genis: true }
}
pub(crate) const fn kod(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: true, sayi: false, tarih: false, genis: false }
}
pub(crate) const fn sayi(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: true, tarih: false, genis: false }
}
pub(crate) const fn tarih(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: true, tarih: true, genis: false }
}
/// Listeden süzülen (kodlu) ama tarihe göre sıralanan sütun.
const fn kod_tarih(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: true, sayi: true, tarih: true, genis: false }
}

/// "Tümü" sütunları. Anahtarlar ortak süzgeç anahtarlarıyla ([`ORTAK`]) ve sorgu parametreleriyle (gorunum, sira,
/// sirala, yon, sayfa, boyut, liste) çakışmamalıdır.
static TUMU: [Sutun; 6] = [
    kod("tur", "Tür"),
    genis("konu", "Konu"),
    // Karara göre süzülür (kabul, ret, bekleniyor …), talep gününe göre sıralanır.
    kod_tarih("talep", "Talep / karar"),
    genis("islem", "İşlem"),
    genis("sonuc", "Sonuç"),
    tarih("son_gun", "Son gün"),
];

/// "Bekleyen süreler" sütunları.
static BEKLEYEN: [Sutun; 7] = [
    kod("tur", "Tür"),
    genis("konu", "Konu"),
    kod("beklenen", "Beklenen"),
    tarih("baslangic", "Başlangıç"),
    tarih("son", "Son gün"),
    sayi("kalan", "Kalan"),
    tarih("kontrol", "Son kontrol"),
];

/// Ortak süzgeç sütunları: (anahtar, kodlu, sınırlı seçenek).
const ORTAK: [(&str, bool, bool); 11] = [
    ("avukat", true, false),
    ("birim", false, false),
    ("dosya_no", false, true),
    ("alacakli", false, true),
    ("borclu", false, true),
    ("kume", true, false),
    ("grup", true, false),
    ("tg", true, false),
    ("yil", true, false),
    ("acilis_yil", true, false),
    ("acilis_ay", true, false),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gorunum {
    Tumu,
    Bekleyen,
    /// "Haciz konabilir": sorguda bulunan varlıklar ([`crate::icra_haciz_varlik`]).
    Varlik,
    /// Taleplerim: gönderilmiş, tensibe bağlanmamış talepler ([`crate::icra_taleplerim`]; ayrı sekme).
    Talep,
}

impl Gorunum {
    pub fn oku(q: &HashMap<String, String>) -> Gorunum {
        match q.get("gorunum").map(String::as_str) {
            Some("bekleyen") => Gorunum::Bekleyen,
            Some("varlik") => Gorunum::Varlik,
            Some("talep") => Gorunum::Talep,
            _ => Gorunum::Tumu,
        }
    }
    pub fn kod(self) -> &'static str {
        match self {
            Gorunum::Tumu => "tumu",
            Gorunum::Bekleyen => "bekleyen",
            Gorunum::Varlik => "varlik",
            Gorunum::Talep => "talep",
        }
    }
    fn sutunlar(self) -> &'static [Sutun] {
        match self {
            Gorunum::Tumu => &TUMU,
            Gorunum::Bekleyen => &BEKLEYEN,
            Gorunum::Varlik => &crate::icra_haciz_varlik::SUTUNLAR,
            Gorunum::Talep => &crate::icra_taleplerim::SUTUNLAR,
        }
    }
    /// Ekrandaki sütun sırası: ortak sütunlar (birim, dosya_no, borclu, alacakli, grup) ve görünümün sütunları. Önemli
    /// olan önce gelir (dar ekranda tablo yana kayar): "Tümü"de işlem ve sonuç, "Bekleyen süreler"de beklenen ve kalan gün.
    fn duzen(self) -> &'static [&'static str] {
        match self {
            Gorunum::Tumu => &["birim", "dosya_no", "borclu", "grup", "tur", "konu", "islem", "sonuc", "son_gun", "talep", "alacakli"],
            Gorunum::Bekleyen => &["birim", "dosya_no", "borclu", "grup", "tur", "beklenen", "kalan", "son", "konu", "baslangic", "kontrol", "alacakli"],
            Gorunum::Varlik => &crate::icra_haciz_varlik::DUZEN,
            Gorunum::Talep => &crate::icra_taleplerim::DUZEN,
        }
    }
    fn gruplar(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Gorunum::Tumu => &GRUPLAR,
            Gorunum::Bekleyen => &BEK_GRUPLAR,
            Gorunum::Varlik => &crate::icra_haciz_varlik::GRUPLAR,
            Gorunum::Talep => &crate::icra_taleplerim::GRUPLAR,
        }
    }
}

/// Hücre: görünen metin, süzgeç değerleri, sıralama sayısı, ipucu ve renk tonu (iyi | bekle | kritik | uyari | notr).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hucre {
    pub metin: String,
    /// Süzgeç değerleri (kodlu sütunda kodlar; boşsa `metin`).
    pub deger: Vec<String>,
    pub sayi: Option<i64>,
    pub ek: String,
    pub ton: &'static str,
}

impl Hucre {
    pub(crate) fn metin(m: impl Into<String>) -> Hucre {
        let m: String = m.into();
        Hucre { metin: m.trim().to_string(), ..Hucre::default() }
    }
    pub(crate) fn kodlu(m: impl Into<String>, kod: &str) -> Hucre {
        let m: String = m.into();
        Hucre { metin: m.trim().to_string(), deger: vec![kod.to_string()], ..Hucre::default() }
    }
    pub(crate) fn tarih(g: Option<NaiveDate>) -> Hucre {
        match g {
            Some(g) => Hucre { metin: gy(g), sayi: Some(i64::from(g.num_days_from_ce())), ..Hucre::default() },
            None => Hucre::default(),
        }
    }
    pub(crate) fn ek(mut self, e: impl Into<String>) -> Hucre {
        let e: String = e.into();
        if !e.trim().is_empty() {
            if !self.ek.is_empty() {
                self.ek.push('\n');
            }
            self.ek.push_str(e.trim());
        }
        self
    }
    pub(crate) fn ton(mut self, t: &'static str) -> Hucre {
        self.ton = t;
        self
    }
}

/// `haciz_zincir` satırı (liste için gereken alanlar).
#[derive(Debug, Clone, Default)]
pub struct Ham {
    pub id: i64,
    pub dosya: i64,
    /// portal | eski | talepsiz
    pub kaynak: String,
    pub kalem: String,
    pub talep_no: Option<i32>,
    pub talep: Option<NaiveDate>,
    pub karar: Option<String>,
    pub karar_gunu: Option<NaiveDate>,
    pub yazi_gunu: Option<NaiveDate>,
    pub yazi_sayisi: i32,
    pub yazi_aday: bool,
    pub tebligat: i32,
    pub teblig: i32,
    pub iade: i32,
    pub cevap: i32,
    pub kep: bool,
    /// `icra_haciz_zincir::Durum::kod`
    pub durum: String,
    pub bekleme: Option<String>,
    pub bek_bas: Option<NaiveDate>,
    pub bek_son: Option<NaiveDate>,
    pub bek_kesin: bool,
    pub ilk_gun: Option<NaiveDate>,
    /// `icra_haciz_kayit::ayrinti`
    pub ayrinti: Value,
}

/// Zincirin dosyası.
#[derive(Debug, Clone, Default)]
pub struct DosyaBilgi {
    pub birim: String,
    pub dosya_no: String,
    pub yil: i32,
    pub sira_no: i32,
    pub acilis: Option<NaiveDate>,
    /// Evrak listesinin UYAP'tan son alındığı gün.
    pub kontrol: Option<NaiveDate>,
    pub alacaklilar: Vec<String>,
    pub borclular: Vec<String>,
    /// "Haciz durumu…" işi bu dosyaya istek atar mı: "" (atar) | denetlenecek | kesinlesmemis | durmus | pasif | ipotek_rehin.
    pub istek: &'static str,
}

#[derive(Debug, Clone)]
pub struct Satir {
    pub zincir: i64,
    pub dosya: i64,
    pub birim: String,
    pub dosya_no: String,
    pub(crate) yil: i32,
    pub(crate) sira_no: i32,
    pub acilis: Option<NaiveDate>,
    pub alacaklilar: Vec<String>,
    pub borclular: Vec<String>,
    pub kume: &'static str,
    pub istek: &'static str,
    /// Kalem kodu.
    pub tur: String,
    pub tg: &'static str,
    pub grup: &'static str,
    /// Görünümün sütunları sırasıyla.
    pub alan: Vec<Hucre>,
    pub(crate) ilk_gun: Option<NaiveDate>,
    /// Taleplerim satırının kalıcı kimliği (elle "Tamamlandı" işareti için; [`crate::icra_taleplerim`]). Öteki görünümlerde boş.
    pub anahtar: String,
    /// Taleplerim satırının günlük iş raporu için bağları ([`crate::gunluk_rapor`]). Öteki görünümlerde `None`.
    pub bag: Option<Box<TalepBag>>,
    /// Dosyada vekil olan avukatlarımız (`avukat.id`; çok avukatlı oturum) ve görünen adları (sıralama, rapor).
    pub avukatlar: Vec<i64>,
    pub avukat_ad: String,
}

/// Taleplerim satırının günlük iş raporu için bağları: hangi evraklar, hangi gönderim kaydı, kim.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TalepBag {
    /// Talebin birim evrak numarası (evrak listesindeki portal talebi; programdan gönderilip görülmeyende yok).
    pub talep_evrak: Option<i32>,
    /// Sonucun (tensip zaptı / reddiyat dekontu) birim evrak numarası; haciz zincirinde zincirin tensibi.
    pub sonuc_evrak: Option<i32>,
    /// Eşlenen gönderim kaydı (`haciz_talebi_gonderim.id`).
    pub gonderim: Option<i64>,
    /// Gönderen ve elle tamamlayan hesap (görünen ad değil).
    pub gonderen_hesap: String,
    pub tamamlayan_hesap: String,
}

pub(crate) fn gy(g: NaiveDate) -> String {
    g.format("%d.%m.%Y").to_string()
}

fn gyo(g: Option<NaiveDate>) -> String {
    g.map(gy).unwrap_or_default()
}

fn kirp(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>().trim_end())
    }
}

/// İlk `en_cok` parça + kalanın sayısı ("A, B +3").
fn kisalt(parcalar: &[String], en_cok: usize, ayrac: &str) -> String {
    let mut m = parcalar.iter().take(en_cok).cloned().collect::<Vec<_>>().join(ayrac);
    if parcalar.len() > en_cok {
        m.push_str(&format!(" +{}", parcalar.len() - en_cok));
    }
    m
}

/// Haczin son günü: haciz gününün bir yıl sonrası (o gün dahil geçerli).
pub fn haciz_son_gunu(haciz_gunu: NaiveDate) -> Option<NaiveDate> {
    haciz_gunu.checked_add_months(Months::new(12))
}

fn gun_coz(v: &Value) -> Option<NaiveDate> {
    v.as_str().and_then(|s| s.get(..10)).and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
}

fn metin_al(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

struct Teb {
    muhatap: String,
    /// Tebligatın çıktığı gün.
    gun: Option<NaiveDate>,
    /// yolda | edildi | iade
    sonuc: String,
    sonuc_gunu: Option<NaiveDate>,
    cevapli: bool,
    cevap_gunu: Option<NaiveDate>,
    /// var | yok | belirsiz | "" (okunmadı)
    cevap_sonucu: String,
    cevap_tutari: Option<i64>,
}

struct Yazi {
    gun: Option<NaiveDate>,
    tur: String,
    kaldirma: bool,
}

/// Zincir ayrıntısının (`icra_haciz_kayit::ayrinti`) liste için okunan hâli.
struct Ayr {
    konular: Vec<String>,
    gerekce: String,
    islem_sonucu: String,
    haciz_gunu: Option<NaiveDate>,
    muhatap_beklenen: Option<i64>,
    yazilar: Vec<Yazi>,
    tebligatlar: Vec<Teb>,
    /// Tebligata bağlanamayan cevapların günleri.
    cevaplar: Vec<Option<NaiveDate>>,
}

/// Maaşta işveren cevabı ("Maaş Bilgisi Evrakı") tebligata barkodla bağlanmaz: zincirde cevap varsa cevabı olmayan her
/// tebligat, kendisinden sonraki (yoksa en son) cevapla cevaplı sayılır. Zincirin durumu da böyle hesaplanır
/// (`icra_haciz_zincir`, "hepsi_cevapli"); önceden işveren satırı "cevap bekleniyor" kalıyordu (kullanıcı, 13.12.2026).
fn ayrinti_coz(v: &Value, kalem: &str) -> Ayr {
    let mut a = ayrinti_ham(v);
    if kalem == "maas" && !a.cevaplar.is_empty() {
        let gunler: Vec<NaiveDate> = a.cevaplar.iter().flatten().copied().collect();
        for t in a.tebligatlar.iter_mut().filter(|t| !t.cevapli) {
            t.cevapli = true;
            t.cevap_gunu = gunler.iter().filter(|c| t.gun.is_none_or(|g| **c >= g)).min().or_else(|| gunler.iter().max()).copied();
        }
    }
    a
}

fn ayrinti_ham(v: &Value) -> Ayr {
    let dizi = |a: &str| v[a].as_array().cloned().unwrap_or_default();
    Ayr {
        konular: dizi("konular").iter().map(metin_al).filter(|s| !s.is_empty()).collect(),
        gerekce: metin_al(&v["gerekce"]),
        islem_sonucu: metin_al(&v["islem_sonucu"]),
        haciz_gunu: gun_coz(&v["haciz_gunu"]),
        muhatap_beklenen: v["muhatap_beklenen"].as_i64(),
        yazilar: dizi("yazilar")
            .iter()
            .map(|y| Yazi { gun: gun_coz(&y["tarih"]), tur: metin_al(&y["tur"]), kaldirma: metin_al(&y["adim"]).starts_with("kaldirma") })
            .collect(),
        tebligatlar: dizi("tebligatlar")
            .iter()
            .map(|t| Teb {
                muhatap: metin_al(&t["muhatap"]),
                gun: gun_coz(&t["gun"]),
                sonuc: metin_al(&t["sonuc"]),
                sonuc_gunu: gun_coz(&t["sonuc_gunu"]),
                cevapli: !t["cevap_no"].is_null(),
                cevap_gunu: gun_coz(&t["cevap_tarihi"]),
                cevap_sonucu: metin_al(&t["cevap_sonucu"]),
                cevap_tutari: t["cevap_tutari"].as_i64(),
            })
            .collect(),
        cevaplar: dizi("cevaplar").iter().map(|c| gun_coz(&c["tarih"])).collect(),
    }
}

/// Banka zincirinin sonucu: gelen cevap sayısı ve (cevaplar okunduysa) hesap bildiren bankalar.
fn banka_sonucu(h: &Ham, a: &Ayr) -> Hucre {
    if h.tebligat == 0 && h.cevap == 0 {
        return Hucre::default();
    }
    if h.cevap == 0 {
        return Hucre::metin("Cevap yok").ton("bekle");
    }
    let oran = if h.tebligat > 0 && h.cevap <= h.tebligat { format!("{}/{} cevap", h.cevap, h.tebligat) } else { format!("{} cevap", h.cevap) };
    let var: Vec<&Teb> = a.tebligatlar.iter().filter(|t| t.cevap_sonucu == "var").collect();
    let okunan = a.tebligatlar.iter().filter(|t| !t.cevap_sonucu.is_empty()).count() as i32;
    if !var.is_empty() {
        let tutar: i64 = var.iter().filter_map(|t| t.cevap_tutari).sum();
        let tutar = if tutar > 0 { format!(" ({} TL)", crate::icra_sorgu_tur::para(tutar as f64 / 100.0)) } else { String::new() };
        return Hucre::metin(format!("{oran} · {} bankada hesap var{tutar}", var.len()))
            .ton("iyi")
            .ek(format!("Hesap bildiren bankalar:\n{}", var.iter().map(|t| t.muhatap.clone()).collect::<Vec<_>>().join("\n")));
    }
    if okunan > 0 && okunan >= h.cevap {
        return Hucre::metin(format!("{oran} · hesap yok")).ton("notr");
    }
    Hucre::metin(oran)
        .ton(if h.cevap >= h.tebligat { "iyi" } else { "bekle" })
        .ek("Cevapların içeriği okunmadı; “Haciz durumu…” kutusundaki banka cevapları seçeneğiyle okunur.")
}

/// Zincirden iki görünümün satırlarını kurar: ("Tümü" satırı, varsa "Bekleyen süreler" satırı). Saf işlev.
pub fn satir_kur(h: &Ham, d: &DosyaBilgi, bugun: NaiveDate) -> (Satir, Option<Satir>) {
    let a = ayrinti_coz(&h.ayrinti, &h.kalem);
    let kalem = h.kalem.as_str();
    let durum = h.durum.as_str();
    let gundur = |g: Option<NaiveDate>| match g {
        Some(g) => format!("Bekleniyor ({} gündür)", (bugun - g).num_days().max(0)),
        None => "Bekleniyor".to_string(),
    };

    // Tür ve konu.
    let tur = Hucre::kodlu(tur_adi(kalem), kalem);
    let mut muhataplar: Vec<String> = Vec::new();
    for t in &a.tebligatlar {
        if !t.muhatap.is_empty() && !muhataplar.contains(&t.muhatap) {
            muhataplar.push(t.muhatap.clone());
        }
    }
    let konu = if !a.konular.is_empty() {
        Hucre::metin(kisalt(&a.konular, 3, " · ")).ek(a.konular.join("\n"))
    } else if !muhataplar.is_empty() {
        Hucre::metin(kisalt(&muhataplar, 2, ", ")).ek(format!("{} muhatap:\n{}", muhataplar.len(), muhataplar.join("\n")))
    } else {
        Hucre::default().ek("Konu bilinmiyor: talep ya da işlem belgesi okunmadı (“Haciz durumu…” okur).")
    };

    // Talep ve karar (tek hücre): "03.01.2026 → Kabul" (karar başka gündeyse günü de yazılır).
    let talep_gunu = gyo(h.talep);
    let kg = if h.karar_gunu.is_some() && h.karar_gunu != h.talep { format!(" {}", gyo(h.karar_gunu)) } else { String::new() };
    let (karar_metni, karar_kodu, karar_tonu): (String, &str, &'static str) = match (h.kaynak.as_str(), h.karar.as_deref()) {
        ("eski", _) => ("eski tür talep".into(), "eski", ""),
        ("portal", None) => (format!("karar {}", gundur(h.talep).to_lowercase()), "bekleniyor", "bekle"),
        (_, Some("kabul")) => (format!("Kabul{kg}"), "kabul", "iyi"),
        (_, Some("ret")) => (format!("Ret{kg}"), "ret", "kritik"),
        (_, Some("kismen")) => (format!("Kısmen kabul{kg}"), "kismen", "bekle"),
        (_, Some("resen")) => (format!("Resen{kg}"), "resen", "iyi"),
        (_, Some(_)) => (format!("karar okunmadı{kg}"), "belirsiz", ""),
        _ => (String::new(), "yok", ""),
    };
    let talep = Hucre {
        metin: [talep_gunu.as_str(), karar_metni.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" → "),
        deger: vec![karar_kodu.to_string()],
        sayi: h.talep.map(|g| i64::from(g.num_days_from_ce())),
        ton: karar_tonu,
        ..Hucre::default()
    }
    .ek(match (h.kaynak.as_str(), karar_kodu) {
        ("eski", _) => "Eski tür talep: yalnız talebin varlığı bilinir; kararı ve işlemi izlenmez.".to_string(),
        (_, "yok") => "Talep kaydı yok: dairenin kendi işlemi ya da eski tür talebin işlemi.".to_string(),
        (_, "belirsiz") => "Tensip zaptı var; bu kalemin kararı evrak listesinden anlaşılmıyor. Tensip okununca belli olur.".to_string(),
        ("portal", _) => match h.talep_no {
            Some(n) => format!("Portal haciz talebi (evrak no {n})"),
            None => "Portal haciz talebi".to_string(),
        },
        _ => String::new(),
    });

    // İşlem: yazı / işlem evrakı ve tebligatlar.
    let yazi = gyo(h.yazi_gunu);
    let yazi_eki = if h.yazi_sayisi > 1 { format!(" (+{})", h.yazi_sayisi - 1) } else { String::new() };
    let islem = match durum {
        "talep_var" | "karar_bekleniyor" | "reddedildi" => Hucre::default(),
        "islem_bekleniyor" => Hucre::metin(gundur(h.karar_gunu)).ton("bekle"),
        _ => match kalem {
            "banka" | "maas" => {
                if h.kep {
                    Hucre::metin(format!("KEP ile gönderildi {yazi}")).ton("iyi").ek("Kamu işveren: yazı KEP ile gider, tebligat beklenmez.")
                } else if h.tebligat == 0 {
                    if h.yazi_sayisi > 0 {
                        Hucre::metin(format!("Yazı {yazi}; tebligat çıkmadı")).ton(if h.cevap > 0 { "notr" } else { "bekle" })
                    } else {
                        Hucre::default()
                    }
                } else {
                    let yolda = (h.tebligat - h.teblig - h.iade).max(0);
                    let mut m = format!("{} tebligat: {} tebliğ", h.tebligat, h.teblig);
                    if h.iade > 0 {
                        m.push_str(&format!(", {} iade", h.iade));
                    }
                    if yolda > 0 {
                        m.push_str(&format!(", {yolda} sonuç bekliyor"));
                    }
                    if let Some(n) = a.muhatap_beklenen.filter(|n| *n > i64::from(h.tebligat)) {
                        m.push_str(&format!(" ({n} muhataptan)"));
                    }
                    Hucre::metin(m).ton(if h.iade > 0 {
                        "kritik"
                    } else if yolda > 0 {
                        "bekle"
                    } else {
                        "iyi"
                    })
                }
            }
            "tasinmaz" => Hucre::metin(format!("Şerh yazısı {yazi}{yazi_eki}")).ton("iyi"),
            "arac" => match a.islem_sonucu.as_str() {
                "uygulandi" => Hucre::metin(format!("Mahrumiyet eklendi {}", gyo(a.haciz_gunu.or(h.yazi_gunu)))).ton("iyi"),
                "kismen" => Hucre::metin(format!("Mahrumiyet kısmen eklendi {}", gyo(a.haciz_gunu.or(h.yazi_gunu)))).ton("bekle"),
                "kaldirildi" => Hucre::metin(format!("Mahrumiyet evrakı {yazi}{yazi_eki}")),
                _ => Hucre::metin(format!("Mahrumiyet evrakı {yazi}{yazi_eki}")).ek("Ekleme ile kaldırma aynı tür evraktır; belge okununca belli olur."),
            },
            "alacak" => Hucre::metin(format!("Dosya alacağına haciz {yazi}{yazi_eki}")).ton("iyi"),
            "sgk" => Hucre::metin(format!("SGK haczi {yazi}{yazi_eki}")).ton("iyi"),
            "posta_ceki" => Hucre::metin(format!("PTT'ye yazı {yazi}")).ton(if h.yazi_aday { "notr" } else { "iyi" }),
            _ if h.yazi_sayisi > 0 => Hucre::metin(format!("İşlem evrakı {yazi}{yazi_eki}")),
            _ => Hucre::default(),
        },
    };
    // İpucu: evraklar ve muhatap başına tebligat.
    let mut dokum: Vec<String> = a
        .yazilar
        .iter()
        .take(8)
        .map(|y| format!("{} · {}{}", gyo(y.gun), y.tur, if y.kaldirma { " (kaldırma)" } else { "" }).trim_start_matches(" · ").to_string())
        .collect();
    if a.yazilar.len() > 8 {
        dokum.push(format!("… {} evrak daha", a.yazilar.len() - 8));
    }
    for t in a.tebligatlar.iter().take(12) {
        let s = match t.sonuc.as_str() {
            "edildi" => format!("tebliğ edildi {}", gyo(t.sonuc_gunu)),
            "iade" => format!("iade döndü {}", gyo(t.sonuc_gunu)),
            _ => "sonuç bekleniyor".to_string(),
        };
        let c = if t.cevapli { format!("; cevap {}", gyo(t.cevap_gunu)) } else { String::new() };
        dokum.push(format!("{}: {}{}", t.muhatap, s.trim(), c.trim_end()));
    }
    if a.tebligatlar.len() > 12 {
        dokum.push(format!("… {} muhatap daha", a.tebligatlar.len() - 12));
    }
    let islem = islem.ek(dokum.join("\n"));

    // Sonuç.
    let son_cevap = a.cevaplar.iter().flatten().copied().chain(a.tebligatlar.iter().filter_map(|t| t.cevap_gunu)).max();
    let kaldirma_gunu = a.yazilar.iter().filter(|y| y.kaldirma).filter_map(|y| y.gun).max();
    let sonuc = match durum {
        "reddedildi" => {
            if a.gerekce.is_empty() {
                Hucre::metin("Talep reddedildi").ton("kritik")
            } else {
                Hucre::metin(format!("Ret gerekçesi: {}", kirp(&a.gerekce, 160))).ton("kritik").ek(a.gerekce.clone())
            }
        }
        "islenemedi" => Hucre::metin(format!("Tapu: şerh işlenemedi {}", gyo(son_cevap))).ton("kritik"),
        "kaldirildi" => Hucre::metin(format!("Haciz kaldırıldı {}", gyo(kaldirma_gunu))).ton("notr"),
        "talep_var" | "karar_bekleniyor" | "islem_bekleniyor" => Hucre::default(),
        _ => match kalem {
            "banka" => banka_sonucu(h, &a),
            "maas" => {
                if h.cevap > 0 {
                    Hucre::metin(format!("İşveren cevabı {}", gyo(son_cevap))).ton("iyi")
                } else if h.tebligat > 0 || h.kep {
                    Hucre::metin("Cevap yok").ton("bekle")
                } else {
                    Hucre::default()
                }
            }
            "tasinmaz" => match a.islem_sonucu.as_str() {
                "yapildi" => Hucre::metin(format!("Tapu: şerh işlendi {}", gyo(a.haciz_gunu.or(son_cevap)))).ton("iyi"),
                "kismen" => Hucre::metin(format!("Tapu: kısmen işlendi {}", gyo(a.haciz_gunu.or(son_cevap)))).ton("bekle"),
                _ if h.cevap > 0 => Hucre::metin(format!("Tapu cevabı {}", gyo(son_cevap))).ton("iyi").ek("Cevabın içeriği okunmadı."),
                _ => Hucre::metin("Tapu cevabı yok").ton("bekle"),
            },
            "arac" => match a.islem_sonucu.as_str() {
                "uygulandi" => Hucre::metin("Haciz uygulandı").ton("iyi"),
                "kismen" => Hucre::metin("Kısmen uygulandı").ton("bekle"),
                _ => Hucre::metin("Belge okunmadı").ton("notr").ek("Mahrumiyet evrakı okunmadı: eklendiği mi kaldırıldığı mı bilinmiyor."),
            },
            "alacak" | "sgk" if durum == "tamam" => Hucre::metin("Haciz uygulandı").ton("iyi"),
            "posta_ceki" if durum == "yazi_gonderildi" => Hucre::metin("Cevap kaydı yok").ton("notr"),
            _ => Hucre::default(),
        },
    };

    // Haczin son günü (yalnız uygulanmış hacizde) ve grup.
    let uygulandi = matches!(durum, "tamam" | "kismen");
    let mut kalan: Option<i64> = None;
    let mut haciz_gunu: Option<NaiveDate> = None;
    let mut son_gun_tarihi: Option<NaiveDate> = None;
    let son_gun = if !uygulandi {
        Hucre::default()
    } else if matches!(kalem, "arac" | "tasinmaz" | "tasinir") {
        let (g, yaklasik) = match a.haciz_gunu {
            Some(g) => (Some(g), false),
            None => (son_cevap.or(h.yazi_gunu), true),
        };
        match g.and_then(|g| haciz_son_gunu(g).map(|s| (g, s))) {
            Some((g, son)) => {
                let k = (son - bugun).num_days();
                kalan = Some(k);
                haciz_gunu = Some(g);
                son_gun_tarihi = Some(son);
                let mut hc = Hucre::tarih(Some(son));
                if yaklasik {
                    hc.metin = format!("≈ {}", hc.metin);
                }
                hc.ton(if k < 0 {
                    "kritik"
                } else if k <= UZERE_GUN {
                    "uyari"
                } else {
                    ""
                })
                .ek(format!(
                    "Haciz günü {}{}. Satış isteme süresi bir yıldır (son gün dahil){}.\nSatış istendiyse haciz düşmez; bu bilgi Satış sekmesiyle gelecek.",
                    gy(g),
                    if yaklasik { " (yaklaşık: belge okunmadı, cevap / yazı gününden)" } else { "" },
                    if k < 0 { format!("; {} gün önce doldu", -k) } else { format!("; {k} gün kaldı") }
                ))
            }
            None => Hucre::default().ek("Haciz günü bilinmiyor."),
        }
    } else {
        Hucre::metin("süresiz").ek("Bu tür hacizde satış isteme süresi yoktur.")
    };
    let grup = match durum {
        "talep_var" => "talep",
        "karar_bekleniyor" => "karar",
        "reddedildi" | "islenemedi" => "red",
        "islem_yapildi" => "okunmadi",
        "kaldirildi" => "kaldirildi",
        "tamam" | "kismen" => match kalan {
            Some(k) if k < 0 => "dustu",
            Some(k) if k <= UZERE_GUN => "uzere",
            _ => "var",
        },
        _ => "islem",
    };

    let satir = |grup: &'static str, alan: Vec<Hucre>| Satir {
        zincir: h.id,
        dosya: h.dosya,
        birim: d.birim.clone(),
        dosya_no: d.dosya_no.clone(),
        yil: d.yil,
        sira_no: d.sira_no,
        acilis: d.acilis,
        alacaklilar: d.alacaklilar.clone(),
        borclular: d.borclular.clone(),
        kume: kume_bul(&d.birim),
        istek: d.istek,
        tur: h.kalem.clone(),
        tg: tur_grubu(kalem),
        grup,
        alan,
        ilk_gun: h.ilk_gun,
        anahtar: String::new(),
        bag: None,
        avukatlar: Vec::new(),
        avukat_ad: String::new(),
    };

    // Bekleyen süreler: zincirin beklediği adım ya da düşmek üzere olan haciz.
    let bekleyen = match (h.bekleme.as_deref(), h.bek_bas, h.bek_son) {
        (Some(ne), Some(bas), Some(son)) => {
            let k = (son - bugun).num_days();
            let grup = if k < 0 && (bugun - bas).num_days() > ESKI_BEKLEYIS_GUN {
                "eski"
            } else if !h.bek_kesin {
                "belirsiz"
            } else if k >= 0 {
                "surede"
            } else {
                "gecikti"
            };
            let (kod, ad): (&str, &str) = match ne {
                "karar" => ("karar", "Karar (tensip)"),
                "islem" => ("islem", "İşlem / yazı"),
                "tebligat" => ("tebligat", "Tebligat çıkışı"),
                _ => ("cevap", "Cevap"),
            };
            Some((grup, Hucre::kodlu(ad, kod), bas, son, k))
        }
        _ if grup == "uzere" => haciz_gunu.zip(son_gun_tarihi).zip(kalan).map(|((g, son), k)| ("dusme", Hucre::kodlu("Haczin düşmesi", "dusme"), g, son, k)),
        _ => None,
    }
    .map(|(bgrup, beklenen, bas, son, k)| {
        let kalan_h = Hucre {
            metin: match k {
                0 => "bugün".to_string(),
                k if k > 0 => format!("{k} gün"),
                k => format!("{} gün geçti", -k),
            },
            sayi: Some(k),
            ton: if k < 0 {
                "kritik"
            } else if k <= 2 {
                "uyari"
            } else {
                ""
            },
            ..Hucre::default()
        };
        let kontrol = Hucre::tarih(d.kontrol).ek("Dosyanın evrak listesinin UYAP'tan son alındığı gün.");
        satir(bgrup, vec![tur.clone(), konu.clone(), beklenen, Hucre::tarih(Some(bas)), Hucre::tarih(Some(son)), kalan_h, kontrol])
    });

    (satir(grup, vec![tur, konu, talep, islem, sonuc, son_gun]), bekleyen)
}

/// Zincirin araç / taşınmaza bağlanması için bilgisi ([`crate::icra_haciz_gecmis`]). Haciz günü belge okunmadıysa
/// yaklaşıktır (son cevap ya da yazı günü; "Haczin son günü" hücresiyle aynı kural).
pub(crate) fn zincir_bilgisi(h: &Ham) -> crate::icra_haciz_gecmis::ZincirBilgi {
    let a = ayrinti_coz(&h.ayrinti, &h.kalem);
    let son_cevap = a.cevaplar.iter().flatten().copied().chain(a.tebligatlar.iter().filter_map(|t| t.cevap_gunu)).max();
    crate::icra_haciz_gecmis::ZincirBilgi {
        id: h.id,
        dosya: h.dosya,
        kalem: h.kalem.clone(),
        konular: a.konular,
        gun: a.haciz_gunu.or(son_cevap).or(h.yazi_gunu),
        ilk: h.ilk_gun.or(h.talep),
        uygulandi: matches!(h.durum.as_str(), "tamam" | "kismen"),
    }
}

/// Yerini aynı varlıktaki daha yeni haczimizin aldığı zincirin satırı: düşme uyarısı kalkar.
pub(crate) fn yenilendi_isle(t: &mut Satir, yeni: NaiveDate) {
    t.grup = "yenilendi";
    if let Some(h) = t.alan.get_mut(5) {
        h.ton = "";
        let ek = std::mem::take(&mut h.ek);
        *h = std::mem::take(h).ek(format!("Aynı varlığa {} günü yeniden haciz konuldu: bu eski haczin süresi önemli değil.", gy(yeni))).ek(ek);
    }
}

/// Bir tebligatın (muhatabın) "Haciz konabilir" eşleştirmesi için özeti.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MuhatapOzeti {
    pub ad: String,
    /// Tebligatın çıktığı gün.
    pub gun: Option<NaiveDate>,
    /// yolda | edildi | iade
    pub sonuc: String,
    pub sonuc_gunu: Option<NaiveDate>,
    pub cevapli: bool,
    pub cevap_gunu: Option<NaiveDate>,
    /// var | yok | belirsiz | "" (okunmadı)
    pub cevap_sonucu: String,
    pub cevap_tutari: Option<i64>,
}

/// Zincirin "Haciz konabilir" eşleştirmesi için özeti ([`crate::icra_haciz_varlik::karar_ver`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZincirOzeti {
    pub id: i64,
    pub kalem: String,
    /// "Tümü" görünümündeki durum grubu ([`GRUPLAR`]).
    pub grup: &'static str,
    pub grup_etiket: String,
    /// Kalemin konusu (talep / tensip / işlem belgesi okunduysa).
    pub konular: Vec<String>,
    pub muhataplar: Vec<MuhatapOzeti>,
    pub ilk_gun: Option<NaiveDate>,
    pub haciz_gunu: Option<NaiveDate>,
    pub son_gun: Option<NaiveDate>,
    pub kep: bool,
    /// "Talep / karar · işlem · sonuç" hücrelerinin metni.
    pub ozet: String,
}

/// Zincirin özeti; `t` zincirin "Tümü" satırıdır ([`satir_kur`]).
pub fn zincir_ozeti(h: &Ham, t: &Satir) -> ZincirOzeti {
    let a = ayrinti_coz(&h.ayrinti, &h.kalem);
    ZincirOzeti {
        id: h.id,
        kalem: h.kalem.clone(),
        grup: t.grup,
        grup_etiket: grup_etiketi(&GRUPLAR, t.grup),
        konular: a.konular,
        muhataplar: a
            .tebligatlar
            .into_iter()
            .map(|x| MuhatapOzeti {
                ad: x.muhatap,
                gun: x.gun,
                sonuc: x.sonuc,
                sonuc_gunu: x.sonuc_gunu,
                cevapli: x.cevapli,
                cevap_gunu: x.cevap_gunu,
                cevap_sonucu: x.cevap_sonucu,
                cevap_tutari: x.cevap_tutari,
            })
            .collect(),
        ilk_gun: h.ilk_gun,
        haciz_gunu: a.haciz_gunu,
        son_gun: t.alan.get(5).and_then(|x| x.sayi).and_then(|n| i32::try_from(n).ok()).and_then(NaiveDate::from_num_days_from_ce_opt),
        kep: h.kep,
        ozet: (2..5).filter_map(|i| t.alan.get(i)).map(|x| x.metin.clone()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" · "),
    }
}

/// `haciz_zincir z` satırının liste için okunan sütunları ([`ham_oku`] ile aynı sırada).
const HAM_SUTUNLARI: &str = "z.id, z.dosya_id, z.kaynak, z.kalem, z.talep_evrak_no, z.talep_tarihi::date, z.karar, z.karar_tarihi::date, z.yazi_tarihi::date,
                        z.yazi_sayisi, z.yazi_aday, z.tebligat_sayisi, z.teblig_sayisi, z.iade_sayisi, z.cevap_sayisi, z.kep, z.durum,
                        z.bekleme, z.bekleme_baslangic, z.bekleme_son_gun, z.bekleme_kesin, z.ilk_gun, z.ayrinti";

fn ham_oku(s: &postgres::Row) -> Ham {
    Ham {
        id: s.get(0),
        dosya: s.get(1),
        kaynak: s.get(2),
        kalem: s.get(3),
        talep_no: s.get(4),
        talep: s.get(5),
        karar: s.get(6),
        karar_gunu: s.get(7),
        yazi_gunu: s.get(8),
        yazi_sayisi: s.get(9),
        yazi_aday: s.get(10),
        tebligat: s.get(11),
        teblig: s.get(12),
        iade: s.get(13),
        cevap: s.get(14),
        kep: s.get(15),
        durum: s.get(16),
        bekleme: s.get(17),
        bek_bas: s.get(18),
        bek_son: s.get(19),
        bek_kesin: s.get(20),
        ilk_gun: s.get(21),
        ayrinti: s.get(22),
    }
}

/// Dosya kartı: dosyanın bütün haciz adımları (en yenisi üstte), liste hücreleriyle aynı metinler ve ayrıntı: evraklar,
/// muhatap başına tebligat ve cevap, bağlanamayan cevaplar, ret gerekçesi, beklenen süre. Kapsam denetimi yoktur: kapalı
/// ya da rolümüzün bilinmediği dosyanın kayıtlı adımları da gösterilir. Yalnız büro veritabanı.
pub fn dosya_ayrintisi<C: GenericClient>(c: &mut C, dosya: i64, bugun: NaiveDate) -> Result<Value, String> {
    let kontrol: Option<NaiveDate> =
        c.query_opt("SELECT evrak_listesi_zamani::date FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.and_then(|s| s.get(0));
    let d = DosyaBilgi { kontrol, ..DosyaBilgi::default() };
    let hamlar: Vec<Ham> = c
        .query(&format!("SELECT {HAM_SUTUNLARI} FROM haciz_zincir z WHERE z.dosya_id = $1 ORDER BY z.ilk_gun DESC NULLS LAST, z.id DESC"), &[&dosya])
        .map_err(hata)?
        .iter()
        .map(ham_oku)
        .collect();
    let hucre = |x: &Hucre| json!({"m": x.metin, "ek": x.ek, "ton": x.ton});
    // Araç ve taşınmazlar: son sorgu + zincirler; eski haciz o varlığın geçmişidir (icra_haciz_gecmis).
    let varliklar = crate::icra_haciz_gecmis::oku(c, &[dosya])?;
    let bilgiler: Vec<crate::icra_haciz_gecmis::ZincirBilgi> = hamlar.iter().map(zincir_bilgisi).collect();
    let yenilenen = crate::icra_haciz_gecmis::yenilenenler(&bilgiler, &varliklar);
    let mut gecmis_zincirleri: Vec<crate::icra_haciz_gecmis::GecmisZinciri> = Vec::new();
    let zincirler: Vec<Value> = hamlar
        .iter()
        .zip(&bilgiler)
        .map(|(h, bilgi)| {
            let (mut s, mut b) = satir_kur(h, &d, bugun);
            if let Some(yeni) = yenilenen.get(&h.id) {
                yenilendi_isle(&mut s, *yeni);
                b = b.filter(|b| b.grup != "dusme");
            }
            let bagli = crate::icra_haciz_gecmis::bagla(bilgi, &varliklar);
            gecmis_zincirleri.push(crate::icra_haciz_gecmis::GecmisZinciri {
                b: bilgi.clone(),
                grup: s.grup,
                etiket: grup_etiketi(&GRUPLAR, s.grup),
                ozet: (2..5).filter_map(|i| s.alan.get(i)).map(|x| x.metin.clone()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" · "),
            });
            let a = ayrinti_coz(&h.ayrinti, &h.kalem);
            let ton = GRUPLAR.iter().find(|g| g.0 == s.grup).map(|g| g.2).unwrap_or("notr");
            // "Bekleyen süreler" satırının hücreleri: 2 beklenen, 3 başlangıç, 4 son gün, 5 kalan.
            let bekleme = b.map(|b| {
                json!({"ad": b.alan[2].metin, "baslangic": b.alan[3].metin, "son": b.alan[4].metin, "kalan": b.alan[5].metin, "ton": b.alan[5].ton,
                       "grup": b.grup, "grup_etiket": grup_etiketi(&BEK_GRUPLAR, b.grup)})
            });
            json!({
                "z": h.id, "tur": h.kalem, "tur_adi": tur_adi(&h.kalem), "kaynak": h.kaynak,
                // Dosya penceresi (4. aşama): talep günü ve zincir durumu, iş önerisi için.
                "talep_gunu": gyo(h.talep), "talep_iso": h.talep.map(|t| t.to_string()), "durum_kod": h.durum, "karar": h.karar,
                "tebligat_sayi": h.tebligat, "teblig_sayi": h.teblig, "iade_sayi": h.iade, "yazi_sayi": h.yazi_sayisi, "grup": s.grup, "grup_etiket": grup_etiketi(&GRUPLAR, s.grup), "ton": ton,
                "varliklar": bagli,
                "konu": hucre(&s.alan[1]), "talep": hucre(&s.alan[2]), "islem": hucre(&s.alan[3]), "sonuc": hucre(&s.alan[4]), "son_gun": hucre(&s.alan[5]),
                "bekleme": bekleme, "gerekce": a.gerekce, "konular": a.konular, "kep": h.kep,
                "yazilar": a.yazilar.iter().map(|y| json!({"gun": gyo(y.gun), "tur": y.tur, "kaldirma": y.kaldirma})).collect::<Vec<_>>(),
                "tebligatlar": a.tebligatlar.iter().map(|t| {
                    let (sonuc, ton) = match t.sonuc.as_str() {
                        "edildi" => (format!("tebliğ edildi {}", gyo(t.sonuc_gunu)), "iyi"),
                        "iade" => (format!("iade döndü {}", gyo(t.sonuc_gunu)), "kritik"),
                        _ => ("sonuç bekleniyor".to_string(), "bekle"),
                    };
                    let cevap = if !t.cevapli {
                        String::new()
                    } else {
                        let ek = match t.cevap_sonucu.as_str() {
                            "var" => match t.cevap_tutari.filter(|k| *k > 0) {
                                Some(k) => format!(": hesap var ({} TL)", crate::icra_sorgu_tur::para(k as f64 / 100.0)),
                                None => ": hesap var".to_string(),
                            },
                            "yok" => ": hesap yok".to_string(),
                            _ => String::new(),
                        };
                        format!("{}{ek}", gyo(t.cevap_gunu))
                    };
                    json!({"muhatap": t.muhatap, "sonuc": sonuc.trim(), "ton": ton, "cevap": cevap.trim(), "hesap": t.cevap_sonucu == "var"})
                }).collect::<Vec<_>>(),
                "cevaplar": a.cevaplar.iter().map(|g| gyo(*g)).collect::<Vec<_>>(),
            })
        })
        .collect();
    // Varlık kartları: sorgu ayrıntısı (Borçlular sekmesindeki araç / taşınmaz bilgisi) + haciz durumu ve geçmişi.
    let mut ayrinti: HashMap<i64, Value> = HashMap::new();
    let mut kartlar = Vec::new();
    for (i, v) in varliklar.iter().enumerate() {
        if !ayrinti.contains_key(&v.sorgu) {
            let x = if v.tur == "arac" { crate::sorgu_varlik::arac_sonuclari(c, v.sorgu)? } else { crate::sorgu_varlik::tapu_sonuclari(c, v.sorgu)? };
            ayrinti.insert(v.sorgu, x);
        }
        let bilgi = ayrinti[&v.sorgu].as_array().and_then(|l| l.iter().find(|x| x["id"].as_i64() == Some(v.kayit))).cloned().unwrap_or(Value::Null);
        let bagli: Vec<&crate::icra_haciz_gecmis::GecmisZinciri> =
            gecmis_zincirleri.iter().filter(|z| crate::icra_haciz_gecmis::bagla(&z.b, &varliklar).contains(&i)).collect();
        let (durum, gecmis) = crate::icra_haciz_gecmis::gecmis(v, &bagli, bugun);
        kartlar.push(json!({"tur": v.tur, "tur_adi": tur_adi(v.tur), "konu": v.konu, "bag": v.bag, "sorgu_gunu": gyo(v.sorgu_gunu),
                            "durum": durum, "gecmis": gecmis, "bilgi": bilgi}));
    }
    Ok(json!({"zincirler": zincirler, "varliklar": kartlar, "kontrol": gyo(kontrol), "bugun": bugun.to_string()}))
}

/// Kapsamdaki zincirlerin iki görünümdeki satırları.
pub struct Kapsam {
    pub tumu: Vec<Satir>,
    pub bekleyen: Vec<Satir>,
    /// "Haciz konabilir": sorguda bulunan varlıklar (haciz adımı olmayan dosyalarınki dahil).
    pub varlik: Vec<Satir>,
    /// Taleplerim: tensibe bağlanmamış talepler.
    pub talep: Vec<Satir>,
    /// Rolümüzün bilinmediği ya da alacaklı vekili olmadığımız dosyalardaki zincirler (listede yok).
    pub rol_disi: usize,
}

/// Zincirleri ve dosyalarını okur; satırları kurar. Yalnız büro veritabanı.
pub fn satirlari_oku<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<Kapsam, String> {
    satirlari_oku_rapor(c, bugun, None)
}

/// `talep_bas`: Taleplerim'de sonuçlananlar bu günden de gösterilsin (personel raporunun ilk günü).
pub(crate) fn satirlari_oku_rapor<C: GenericClient>(c: &mut C, bugun: NaiveDate, talep_bas: Option<NaiveDate>) -> Result<Kapsam, String> {
    let hamlar: Vec<Ham> = c
        .query(&format!("SELECT {HAM_SUTUNLARI} FROM haciz_zincir z JOIN dosya d ON d.id = z.dosya_id WHERE {UYGUN}"), &[])
        .map_err(hata)?
        .iter()
        .map(ham_oku)
        .collect();
    let mut idler: HashSet<i64> = hamlar.iter().map(|h| h.dosya).collect();
    // Varlık görünümü: haciz adımı olmasa da sorgusu yapılmış dosyalar.
    for s in c.query(&format!("SELECT DISTINCT s.dosya_id FROM borclu_sorgu s JOIN dosya d ON d.id = s.dosya_id WHERE {UYGUN} AND s.sorgulama_zamani IS NOT NULL"), &[]).map_err(hata)? {
        idler.insert(s.get(0));
    }
    // Taleplerim: programdan talep gönderilen ve portal genel talebi olan dosyalar.
    for s in c
        .query(
            &format!(
                "SELECT DISTINCT g.dosya_id FROM haciz_talebi_gonderim g JOIN dosya d ON d.id = g.dosya_id WHERE {UYGUN} AND g.sonuc IN ('gonderildi', 'belirsiz')
                 UNION SELECT DISTINCT e.dosya_id FROM evrak e JOIN dosya d ON d.id = e.dosya_id WHERE {UYGUN} AND e.evrak_turu ILIKE 'Avukat Portal%'"
            ),
            &[],
        )
        .map_err(hata)?
    {
        idler.insert(s.get(0));
    }
    let mut idler: Vec<i64> = idler.into_iter().collect();
    idler.sort_unstable();
    // İstek kuralı Sorgu sekmesiyle aynıdır (tek yerde: `dosya_kapsami`).
    let kapsam = crate::icra_sorgu_liste::dosya_kapsami(c, &idler, bugun)?;
    let denetlenecek: HashSet<i64> = kapsam.denetlenebilir.iter().copied().collect();
    let alacakli_ad = crate::icra_api::ad_sql("a");
    let borclu_ad = crate::icra_api::ad_sql("t");
    let mut dosyalar: HashMap<i64, DosyaBilgi> = HashMap::new();
    // Taleplerim (08.12.2026, kullanıcı: "talep gönderdim, Taleplerim'e düşmedi"): rolümüz bilinmeyen ya da alacaklı
    // vekili görünmediğimiz dosyada da bizim gönderdiğimiz talepler görünür (yalnız onlar: karşı tarafın portal
    // talepleri değil). Öteki görünümler bu dosyaları göstermez.
    let gonderilen: HashSet<i64> = c
        .query("SELECT DISTINCT dosya_id FROM haciz_talebi_gonderim WHERE sonuc IN ('gonderildi', 'belirsiz')", &[])
        .map_err(hata)?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut talep_ek: HashMap<i64, DosyaBilgi> = HashMap::new();
    for s in c
        .query(
            &format!(
                "SELECT d.id, b.ad, d.dosya_no, d.yil, d.sira_no, d.acilis_tarihi::date, d.evrak_listesi_zamani::date,
                        ARRAY(SELECT {alacakli_ad} FROM dosya_taraf y JOIN taraf a ON a.id = y.taraf_id
                               WHERE y.dosya_id = d.id AND y.rol = 'alacakli' AND y.uyapta_gorulmedi IS NULL ORDER BY y.sira, y.id),
                        ARRAY(SELECT {borclu_ad} FROM dosya_taraf y JOIN taraf t ON t.id = y.taraf_id
                               WHERE y.dosya_id = d.id AND y.rol = 'borclu' AND y.uyapta_gorulmedi IS NULL ORDER BY y.sira, y.id)
                   FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE {UYGUN} AND d.id = ANY($1)"
            ),
            &[&idler],
        )
        .map_err(hata)?
    {
        let id: i64 = s.get(0);
        let istek = match kapsam.neden.get(&id) {
            None => "",
            Some(Disi::Kesinlesmemis) if denetlenecek.contains(&id) => "denetlenecek",
            Some(Disi::Kesinlesmemis) => "kesinlesmemis",
            Some(Disi::Durmus) => "durmus",
            Some(Disi::Pasif) => "pasif",
            Some(Disi::IpotekRehin) => "ipotek_rehin",
            // Bizim talep gönderdiğimiz dosya yalnız Taleplerim'de (yalnız bizim talepler).
            Some(Disi::AlacakliDegiliz | Disi::RolBilinmiyor) if gonderilen.contains(&id) => "rol_disi",
            // Rolümüz bilinmiyor / alacaklı vekili değiliz / borçlusu kayıtlı değil: listede yok.
            Some(Disi::AlacakliDegiliz | Disi::RolBilinmiyor | Disi::Tur) => continue,
        };
        (if istek == "rol_disi" { &mut talep_ek } else { &mut dosyalar }).insert(
            id,
            DosyaBilgi {
                birim: s.get(1),
                dosya_no: s.get(2),
                yil: s.get(3),
                sira_no: s.get(4),
                acilis: s.get(5),
                kontrol: s.get(6),
                alacaklilar: s.get(7),
                borclular: s.get(8),
                istek,
            },
        );
    }
    let mut out = Kapsam { tumu: Vec::new(), bekleyen: Vec::new(), varlik: Vec::new(), talep: Vec::new(), rol_disi: 0 };
    let mut ozetler: HashMap<i64, Vec<ZincirOzeti>> = HashMap::new();
    let yenilenen = {
        let mut kimlikler: Vec<i64> = hamlar.iter().filter(|h| matches!(h.kalem.as_str(), "arac" | "tasinmaz")).map(|h| h.dosya).collect();
        kimlikler.sort_unstable();
        kimlikler.dedup();
        let varliklar = crate::icra_haciz_gecmis::oku(c, &kimlikler)?;
        let bilgiler: Vec<crate::icra_haciz_gecmis::ZincirBilgi> = hamlar.iter().filter(|h| matches!(h.kalem.as_str(), "arac" | "tasinmaz")).map(zincir_bilgisi).collect();
        crate::icra_haciz_gecmis::yenilenenler(&bilgiler, &varliklar)
    };
    for h in &hamlar {
        let Some(d) = dosyalar.get(&h.dosya) else {
            out.rol_disi += 1;
            continue;
        };
        let (mut t, mut b) = satir_kur(h, d, bugun);
        if let Some(yeni) = yenilenen.get(&h.id) {
            yenilendi_isle(&mut t, *yeni);
            b = b.filter(|b| b.grup != "dusme");
        }
        ozetler.entry(h.dosya).or_default().push(zincir_ozeti(h, &t));
        out.tumu.push(t);
        out.bekleyen.extend(b);
    }
    out.varlik = crate::icra_haciz_varlik::satirlari_oku(c, &dosyalar, &ozetler, bugun)?;
    out.talep = {
        let yalniz_bizim: HashSet<i64> = talep_ek.keys().copied().collect();
        let mut talep_dosyalari = dosyalar.clone();
        talep_dosyalari.extend(talep_ek);
        crate::icra_taleplerim::satirlar(c, &hamlar, &talep_dosyalari, bugun, talep_bas, &yalniz_bizim)?
    };
    // Avukat sütunu (çok avukatlı oturum, 14.12.2026): dosyada vekil olan avukatlarımız.
    let la = crate::avukat_veri::ListeAvukatlari::oku(c)?;
    for s in out.tumu.iter_mut().chain(out.bekleyen.iter_mut()).chain(out.varlik.iter_mut()).chain(out.talep.iter_mut()) {
        s.avukatlar = la.dosyanin(s.dosya);
        s.avukat_ad = la.adlar(&s.avukatlar);
    }
    Ok(out)
}

impl Satir {
    fn degerler(&self, k: &str, sutunlar: &[Sutun]) -> Vec<String> {
        let bir = |x: &str| vec![x.to_string()];
        match k {
            "birim" => bir(&self.birim),
            "dosya_no" => bir(&self.dosya_no),
            "alacakli" => self.alacaklilar.clone(),
            "borclu" => self.borclular.clone(),
            "kume" => bir(self.kume),
            "grup" => bir(self.grup),
            "tg" => bir(self.tg),
            "avukat" => crate::avukat_veri::avukat_degerleri(&self.avukatlar),
            "yil" => vec![if self.yil > 0 { self.yil.to_string() } else { String::new() }],
            "acilis_yil" => vec![self.acilis.map(|g| g.year().to_string()).unwrap_or_default()],
            "acilis_ay" => vec![self.acilis.map(|g| g.month().to_string()).unwrap_or_default()],
            _ => match sutunlar.iter().position(|s| s.k == k).and_then(|i| self.alan.get(i)) {
                Some(a) if !a.deger.is_empty() => a.deger.clone(),
                Some(a) => bir(&a.metin),
                None => bir(""),
            },
        }
    }

    fn json(&self, gruplar: &[(&str, &str, &str)]) -> Value {
        json!({
            "z": self.zincir, "dosya": self.dosya, "birim": self.birim, "dosya_no": self.dosya_no, "alacaklilar": self.alacaklilar,
            "borclular": self.borclular, "kume": self.kume, "tur": self.tur, "tg": self.tg, "grup": self.grup,
            "grup_etiket": grup_etiketi(gruplar, self.grup), "istek": self.istek,
            "alan": self.alan.iter().map(|a| json!({"m": a.metin, "ek": a.ek, "ton": a.ton})).collect::<Vec<_>>(),
            "a": self.anahtar,
            "avukatlar": self.avukatlar,
        })
    }
}

fn grup_etiketi(gruplar: &[(&str, &str, &str)], kod: &str) -> String {
    gruplar.iter().find(|g| g.0 == kod).map(|g| g.1).unwrap_or("(bilinmiyor)").to_string()
}

// ── Süzgeç ve sıralama (Sorgu tür listeleriyle aynı kurallar) ────────────────────────────────────

#[derive(Debug, Default, Clone)]
pub struct Filtre {
    pub acilis: (Option<NaiveDate>, Option<NaiveDate>),
    pub liste: Option<i64>,
    pub sutun: HashMap<&'static str, String>,
    /// Süzgeç sırası (Dosya Listesi ile aynı kural).
    pub sira: Vec<&'static str>,
    pub sirala: String,
    pub azalan: bool,
    pub sayfa: usize,
    pub boyut: usize,
}

/// Görünümün bütün süzgeç sütunları: (anahtar, kodlu, sınırlı seçenek).
fn suzgec_sutunlari(sutunlar: &'static [Sutun]) -> Vec<(&'static str, bool, bool)> {
    ORTAK.iter().copied().chain(sutunlar.iter().map(|s| (s.k, s.kodlu, !s.kodlu))).collect()
}

impl Filtre {
    pub fn oku(q: &HashMap<String, String>, sutunlar: &'static [Sutun]) -> Filtre {
        let gun = |a: &str| q.get(a).and_then(|v| crate::icra_veri::tarih::gun_coz(v));
        let hepsi = suzgec_sutunlari(sutunlar);
        let mut sutun = HashMap::new();
        for (k, _, _) in &hepsi {
            if let Some(v) = q.get(*k).filter(|v| !v.is_empty()) {
                sutun.insert(*k, v.clone());
            }
        }
        let mut sira: Vec<&'static str> = Vec::new();
        for a in q.get("sira").map(String::as_str).unwrap_or("").split(',') {
            if let Some((k, _, _)) = hepsi.iter().find(|s| s.0 == a.trim()) {
                if sutun.contains_key(k) && !sira.contains(k) {
                    sira.push(k);
                }
            }
        }
        Filtre {
            acilis: (gun("acilis_bas"), gun("acilis_son")),
            liste: crate::icra_listeler::liste_oku(q),
            sutun,
            sira,
            sirala: q.get("sirala").cloned().unwrap_or_default(),
            azalan: q.get("yon").is_some_and(|y| y == "azalan"),
            sayfa: q.get("sayfa").and_then(|v| v.parse().ok()).unwrap_or(1),
            boyut: q.get("boyut").and_then(|v| v.parse().ok()).unwrap_or(100),
        }
    }
    fn deger(&self, k: &str) -> &str {
        self.sutun.get(k).map(String::as_str).unwrap_or("")
    }
    fn sayimda_uygula(&self, i: &str, j: &str) -> bool {
        if self.sira.is_empty() {
            return true;
        }
        match (self.sira.iter().position(|s| *s == i), self.sira.iter().position(|s| *s == j)) {
            (Some(pi), Some(pj)) => pj < pi,
            _ => true,
        }
    }
}

fn sutun_uyar(kodlu: bool, f: &str, degerler: &[String]) -> bool {
    if f.is_empty() {
        return true;
    }
    let bos = [String::new()];
    let degerler = if degerler.is_empty() { &bos[..] } else { degerler };
    if kodlu {
        return match haric_listesi(f) {
            Some(haric) => !degerler.iter().any(|d| haric.contains(&d.as_str())),
            None => degerler.iter().any(|d| f.split(AYRAC).any(|x| x == d)),
        };
    }
    if f.starts_with('!') {
        degerler.iter().all(|d| metin_uyar(f, d))
    } else {
        degerler.iter().any(|d| metin_uyar(f, d))
    }
}

fn aralikta(g: Option<NaiveDate>, (bas, son): (Option<NaiveDate>, Option<NaiveDate>)) -> bool {
    (bas.is_none() && son.is_none()) || g.is_some_and(|g| bas.is_none_or(|b| g >= b) && son.is_none_or(|s| g <= s))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Anahtar {
    Sayi(i64, i64),
    Metin(Vec<(u8, u64)>),
}

fn sirala_anahtari(s: &Satir, alan: &str, g: Gorunum) -> Option<Anahtar> {
    let metin = |x: &str| (!x.trim().is_empty()).then(|| Anahtar::Metin(tr_sira_anahtari(x.trim())));
    match alan {
        "birim" => metin(&s.birim),
        "dosya_no" => Some(Anahtar::Sayi(i64::from(s.yil), i64::from(s.sira_no))),
        "alacakli" => metin(&s.alacaklilar.join(", ")),
        "borclu" => metin(&s.borclular.join(", ")),
        "kume" => KUMELER.iter().position(|k| k.0 == s.kume).map(|i| Anahtar::Sayi(i as i64, 0)),
        "grup" => g.gruplar().iter().position(|x| x.0 == s.grup).map(|i| Anahtar::Sayi(i as i64, 0)),
        "avukat" => metin(&s.avukat_ad),
        _ => {
            let sutunlar = g.sutunlar();
            let i = sutunlar.iter().position(|c| c.k == alan)?;
            let a = s.alan.get(i)?;
            if sutunlar[i].sayi {
                a.sayi.map(|n| Anahtar::Sayi(n, 0))
            } else {
                metin(&a.metin)
            }
        }
    }
}

/// Seçilen sütuna göre (boşlar sonda); eşitlikte daire, dosya no ve zincirin ilk günü. Sütun seçilmemişse "Tümü"
/// bu yerleşik sırayla (dosyanın zincirleri art arda), "Bekleyen süreler" kalan güne göre (en çok geciken önce) gelir.
fn sirala(satirlar: &mut [Satir], alan: &str, azalan: bool, g: Gorunum) {
    let yerinde = |a: &Satir, b: &Satir| {
        tr_sira_anahtari(&a.birim)
            .cmp(&tr_sira_anahtari(&b.birim))
            .then((a.yil, a.sira_no).cmp(&(b.yil, b.sira_no)))
            .then(a.dosya.cmp(&b.dosya))
            .then(a.ilk_gun.cmp(&b.ilk_gun))
            .then(a.zincir.cmp(&b.zincir))
    };
    let (alan, azalan) = if alan.is_empty() && g == Gorunum::Bekleyen {
        ("kalan", false)
    } else if alan.is_empty() && g == Gorunum::Talep {
        ("gecen", true)
    } else {
        (alan, azalan)
    };
    satirlar.sort_by(|a, b| {
        match (sirala_anahtari(a, alan, g), sirala_anahtari(b, alan, g)) {
            (Some(x), Some(y)) => {
                let o = x.cmp(&y);
                if azalan {
                    o.reverse()
                } else {
                    o
                }
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(|| yerinde(a, b))
    });
}

type Sayim = HashMap<&'static str, HashMap<String, i64>>;

fn suz(satirlar: Vec<Satir>, f: &Filtre, g: Gorunum) -> (Vec<Satir>, Sayim) {
    let sutunlar = g.sutunlar();
    let hepsi = suzgec_sutunlari(sutunlar);
    let yazi_mi = |kodlu: bool, v: &str| !kodlu && !v.is_empty() && !v.starts_with('=') && !v.starts_with('!');
    let mut sayim: Sayim = HashMap::new();
    let mut gecen = Vec::new();
    for s in satirlar {
        if !aralikta(s.acilis, f.acilis) {
            continue;
        }
        let degerler: Vec<Vec<String>> = hepsi.iter().map(|c| s.degerler(c.0, sutunlar)).collect();
        let uyum: Vec<bool> = hepsi.iter().zip(&degerler).map(|(c, d)| sutun_uyar(c.1, f.deger(c.0), d)).collect();
        for (i, c) in hepsi.iter().enumerate() {
            let digerleri = uyum.iter().enumerate().all(|(j, u)| j == i || *u || !f.sayimda_uygula(c.0, hepsi[j].0));
            if digerleri && (!yazi_mi(c.1, f.deger(c.0)) || uyum[i]) {
                let say = sayim.entry(c.0).or_default();
                let tekil: HashSet<&String> = degerler[i].iter().collect();
                for d in tekil {
                    *say.entry(d.clone()).or_default() += 1;
                }
            }
        }
        if uyum.iter().all(|x| *x) {
            gecen.push(s);
        }
    }
    sirala(&mut gecen, &f.sirala, f.azalan, g);
    (gecen, sayim)
}

/// Süzgeç kutusundaki değerin görünen adı.
fn etiket(g: Gorunum, k: &str, d: &str) -> String {
    match (k, d) {
        ("kume", d) => KUMELER.iter().find(|x| x.0 == d).map(|x| x.1).unwrap_or(d).to_string(),
        ("grup", d) => grup_etiketi(g.gruplar(), d),
        ("tg", d) => TUR_GRUPLARI.iter().find(|x| x.0 == d).map(|x| x.1).unwrap_or(d).to_string(),
        ("tur", d) => tur_adi(d).to_string(),
        ("talep", d) => match d {
            "kabul" => "Kabul",
            "ret" => "Ret",
            "kismen" => "Kısmen kabul",
            "resen" => "Resen",
            "belirsiz" => "Karar okunmadı",
            "bekleniyor" => "Karar bekleniyor",
            "eski" => "Eski tür talep",
            _ => "(talep yok)",
        }
        .to_string(),
        ("beklenen", d) => match d {
            "karar" => "Karar (tensip)",
            "islem" => "İşlem / yazı",
            "tebligat" => "Tebligat çıkışı",
            "cevap" => "Cevap",
            "dusme" => "Haczin düşmesi",
            d => d,
        }
        .to_string(),
        ("degisim", d) => crate::icra_haciz_varlik::degisim_etiketi(d).to_string(),
        ("kaynak", d) if g == Gorunum::Talep => crate::icra_taleplerim::kaynak_etiketi(d).to_string(),
        ("sonuc", d) if g == Gorunum::Talep => crate::icra_taleplerim::sonuc_etiketi(d).to_string(),
        ("uyari", d) => crate::icra_haciz_varlik::uyari_etiketi(d).to_string(),
        ("acilis_yil" | "acilis_ay", "") => "(tarihsiz)".into(),
        ("acilis_ay", d) => d.parse::<usize>().ok().and_then(|n| AYLAR.get(n.wrapping_sub(1))).map(|a| a.to_string()).unwrap_or_else(|| d.into()),
        (_, "") => "(boş)".into(),
        (_, d) => d.to_string(),
    }
}

/// Görünümün süzülmüş satırları.
struct Suzulmus {
    g: Gorunum,
    f: Filtre,
    satirlar: Vec<Satir>,
    sayim: Sayim,
    genel_toplam: usize,
    /// Görünüm çubuğundaki sayılar: (tümü, bekleyen: eski bekleyişler hariç, haciz konabilir + yeniden konabilir varlık).
    adetler: (usize, usize, usize),
    talep_adet: usize,
    rol_disi: usize,
    /// Taleplerim: personel raporu (süzgeç) ve satırlardaki personel adları.
    rapor: Option<crate::icra_taleplerim::Rapor>,
    personeller: Vec<String>,
}

fn suzulmus<C: GenericClient>(c: &mut C, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Suzulmus, String> {
    let g = Gorunum::oku(q);
    let f = Filtre::oku(q, g.sutunlar());
    let rapor = if g == Gorunum::Talep { crate::icra_taleplerim::Rapor::oku(q) } else { None };
    let mut k = satirlari_oku_rapor(c, bugun, rapor.as_ref().map(|r| r.bas))?;
    k.tumu = crate::icra_listeler::suz(k.tumu, c, f.liste, |s| s.dosya)?;
    k.bekleyen = crate::icra_listeler::suz(k.bekleyen, c, f.liste, |s| s.dosya)?;
    k.varlik = crate::icra_listeler::suz(k.varlik, c, f.liste, |s| s.dosya)?;
    k.talep = crate::icra_listeler::suz(k.talep, c, f.liste, |s| s.dosya)?;
    let talep_adet = k.talep.iter().filter(|s| !matches!(s.grup, "eski" | "tamam" | "sonuc")).count();
    let personeller = if g == Gorunum::Talep { crate::icra_taleplerim::personeller(&k.talep) } else { Vec::new() };
    if let Some(r) = &rapor {
        k.talep.retain(|s| {
            let (gonderdi, tamamladi) = r.isi(s);
            gonderdi || tamamladi
        });
    }
    let adetler = (
        k.tumu.len(),
        k.bekleyen.iter().filter(|s| s.grup != "eski").count(),
        k.varlik.iter().filter(|s| crate::icra_haciz_varlik::ACILIS_GRUPLARI.contains(&s.grup)).count(),
    );
    let hepsi = match g {
        Gorunum::Tumu => k.tumu,
        Gorunum::Bekleyen => k.bekleyen,
        Gorunum::Varlik => k.varlik,
        Gorunum::Talep => k.talep,
    };
    let genel_toplam = hepsi.len();
    let (satirlar, sayim) = suz(hepsi, &f, g);
    Ok(Suzulmus { g, f, satirlar, sayim, genel_toplam, adetler, talep_adet, rol_disi: k.rol_disi, rapor, personeller })
}

/// Süzgeçteki satırların dosyaları (listedeki sırayla, tekil): "Haciz durumu…" işinin kapsamı.
pub fn dosya_kimlikleri<C: GenericClient>(c: &mut C, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Vec<i64>, String> {
    let mut gorulen = HashSet::new();
    Ok(suzulmus(c, q, bugun)?.satirlar.iter().map(|s| s.dosya).filter(|d| gorulen.insert(*d)).collect())
}

pub fn haciz_listesi<C: GenericClient>(c: &mut C, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Value, String> {
    let Suzulmus { g, f, satirlar, mut sayim, genel_toplam, adetler, talep_adet, rol_disi, rapor, personeller } = suzulmus(c, q, bugun)?;
    let sutunlar = g.sutunlar();
    let gruplar = g.gruplar();
    let toplam = satirlar.len();
    let dosya_sayisi = satirlar.iter().map(|s| s.dosya).collect::<HashSet<_>>().len();
    let boyut = f.boyut.clamp(1, 500);
    let sayfa = f.sayfa.max(1);
    let dilim: Vec<Value> = satirlar.iter().skip((sayfa - 1) * boyut).take(boyut).map(|s| s.json(gruplar)).collect();
    let mut secenekler = serde_json::Map::new();
    for (a, _, sinirli) in suzgec_sutunlari(sutunlar) {
        let say = sayim.remove(a).unwrap_or_default();
        let liste = secenek_sinirli(say, &|d| etiket(g, a, d), if sinirli { SECENEK_SINIRI } else { usize::MAX });
        secenekler.insert(a.to_string(), Value::Array(liste));
    }
    let talep = if g == Gorunum::Talep {
        let rapor = rapor.map(|r| {
            let (mut gonderilen, mut tamamlanan) = (0, 0);
            for s in &satirlar {
                let (a, b) = r.isi(s);
                gonderilen += usize::from(a);
                tamamlanan += usize::from(b);
            }
            json!({"bas": r.bas.to_string(), "son": r.son.to_string(), "personel": r.personel, "gonderilen": gonderilen, "tamamlanan": tamamlanan})
        });
        json!({"ayar": crate::icra_taleplerim::ayar(c)?, "personeller": personeller, "rapor": rapor})
    } else {
        Value::Null
    };
    let mut yanit = json!({
        "gorunum": g.kod(), "talep": talep, "toplam": toplam, "dosya_sayisi": dosya_sayisi, "sayfa": sayfa, "boyut": boyut, "satirlar": dilim,
        "secenekler": secenekler, "secenek_siniri": SECENEK_SINIRI, "genel_toplam": genel_toplam,
        "sutunlar": sutunlar.iter().map(|s| json!({"k": s.k, "ad": s.ad, "kodlu": s.kodlu, "sayi": s.sayi, "tarih": s.tarih, "genis": s.genis})).collect::<Vec<_>>(),
        "duzen": g.duzen(),
        "gruplar": gruplar.iter().map(|(kod, ad, ton)| json!({"kod": kod, "etiket": ad, "ton": ton})).collect::<Vec<_>>(),
        "turler": TUR_GRUPLARI.iter().map(|(kod, ad)| json!({"kod": kod, "etiket": ad})).collect::<Vec<_>>(),
        "kumeler": KUMELER.iter().map(|(kod, ad)| json!({"kod": kod, "etiket": ad})).collect::<Vec<_>>(),
        "gorunumler": [{"kod": "bekleyen", "etiket": "Bekleyen süreler", "adet": adetler.1},
                       {"kod": "varlik", "etiket": "Haciz konabilir", "adet": adetler.2, "acilis": crate::icra_haciz_varlik::ACILIS_GRUPLARI},
                       {"kod": "tumu", "etiket": "Tümü", "adet": adetler.0},
                       {"kod": "talep", "etiket": "Taleplerim", "adet": talep_adet}],
        "rol_disi": rol_disi, "uzere_gun": UZERE_GUN, "eski_gun": ESKI_BEKLEYIS_GUN, "bugun": bugun.to_string(),
    });
    crate::avukat_veri::ListeAvukatlari::oku(c)?.yanit_ekle(&mut yanit);
    Ok(yanit)
}

/// Taleplerim'in Excel çıktısı: süzgeçteki bütün satırlar (sayfalanmaz); rapor süzgeci varsa "Rapordaki iş" sütunu.
pub fn talep_excel<C: GenericClient>(c: &mut C, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Vec<u8>, String> {
    let mut q = q.clone();
    q.insert("gorunum".into(), "talep".into());
    let s = suzulmus(c, &q, bugun)?;
    let sutunlar = s.g.sutunlar();
    let gruplar = s.g.gruplar();
    let mut basliklar: Vec<&str> = vec!["Daire", "Dosya No", "Borçlu", "Alacaklı", "Durum"];
    basliklar.extend(sutunlar.iter().map(|c| c.ad));
    let mut genislik: Vec<u32> = vec![28, 14, 30, 30, 18];
    genislik.extend(sutunlar.iter().map(|c| if c.genis { 50 } else if c.tarih { 12 } else { 20 }));
    if s.rapor.is_some() {
        basliklar.push("Rapordaki iş");
        genislik.push(30);
    }
    let satirlar: Vec<Vec<String>> = s
        .satirlar
        .iter()
        .map(|x| {
            let mut v = vec![x.birim.clone(), x.dosya_no.clone(), x.borclular.join(", "), x.alacaklilar.join(", "), grup_etiketi(gruplar, x.grup)];
            v.extend(x.alan.iter().map(|a| a.metin.clone()));
            if let Some(r) = &s.rapor {
                v.push(r.is_metni(x));
            }
            v
        })
        .collect();
    crate::gerekceli_karar::xlsx_bayt(&basliklar, &satirlar, &genislik)
}

// ── Testler ──────────────────────────────────────────────────────────────────────────────────────

/// Gerçek veritabanı üzerinde senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_kayit as kayit;
    use crate::icra_veri::{dosya_kunyesi_kaydet, YargiTuru};
    let sessiz = |_: &str| {};
    let bugun = chrono::Local::now().date_naive();
    let kunye = |no: &str| {
        json!({"dosyaId": format!("hl-{no}"), "dosyaNo": no, "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
               "birimAdi": "Haciz Listesi Denemesi İcra Dairesi", "birimId": 98701, "dosyaAcilisTarihi": "01.03.2026"})
    };
    let dosya = |c: &mut postgres::Client, no: &str, borclu: &str, vekil: bool| -> i64 {
        let (d, _) = dosya_kunyesi_kaydet(c, &kunye(no), Some(YargiTuru::Icra.kod())).unwrap();
        kayit::dosya_taraf_kaydet(
            c,
            d,
            &[json!({"adi": "LİSTE BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"}), json!({"adi": borclu, "rol": "Borçlu", "kisiKurum": "Kişi"})],
            &sessiz,
        )
        .unwrap();
        if vekil {
            c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE dosya_id = $1 AND rol = 'alacakli'", &[&d]).unwrap();
        }
        d
    };
    let d1 = dosya(c, "2026/901", "LİSTE BORÇLUSU BİR", true);
    let d2 = dosya(c, "2026/902", "LİSTE BORÇLUSU İKİ", true);
    let d3 = dosya(c, "2026/903", "ROLSÜZ BORÇLU", false);
    // d1'in borçlusu UYAP'ta kesinleşmiş; d2'ninki itirazlı (istek atılmaz ama zincirleri görünür).
    c.execute("UPDATE dosya_taraf SET uyap_kesinlesti = true, uyap_kesinlesme_zamani = now() WHERE dosya_id = $1 AND rol = 'borclu'", &[&d1]).unwrap();
    c.execute("UPDATE dosya_taraf SET itiraz_edildi_mi = true WHERE dosya_id = $1 AND rol = 'borclu'", &[&d2]).unwrap();
    for d in [d1, d2] {
        crate::icra_durum::durumlari_guncelle(c, Some(d), bugun, &|_| {}).unwrap();
    }
    c.execute("UPDATE dosya SET evrak_listesi_zamani = now() - interval '2 days' WHERE id = $1", &[&d1]).unwrap();
    let gun = |n: i64| (bugun - chrono::Duration::days(n)).format("%Y-%m-%d").to_string();
    let mut ekle = |dosya: i64, anahtar: &str, kaynak: &str, kalem: &str, durum: &str, ek: Value| {
        let s = |a: &str| ek[a].as_str().map(|x| chrono::NaiveDate::parse_from_str(x, "%Y-%m-%d").unwrap());
        let n = |a: &str| ek[a].as_i64().unwrap_or(0) as i32;
        c.execute(
            "INSERT INTO haciz_zincir (dosya_id, anahtar, kaynak, kalem, talep_evrak_no, talep_tarihi, karar, karar_tarihi, yazi_tarihi, yazi_sayisi,
                                       tebligat_sayisi, teblig_sayisi, iade_sayisi, cevap_sayisi, durum, bekleme, bekleme_baslangic, bekleme_son_gun,
                                       bekleme_kesin, ilk_gun, ayrinti)
             VALUES ($1, $2, $3, $4, $5, $6::date, $7, $8::date, $9::date, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21)",
            &[
                &dosya, &anahtar, &kaynak, &kalem, &ek["talep_no"].as_i64().map(|x| x as i32), &s("talep"), &ek["karar"].as_str(), &s("karar_gunu"), &s("yazi"),
                &n("yazi_sayisi"), &n("tebligat"), &n("teblig"), &n("iade"), &n("cevap"), &durum, &ek["bekleme"].as_str(), &s("bek_bas"), &s("bek_son"),
                &ek["bek_kesin"].as_bool().unwrap_or(true), &s("ilk_gun"), &ek.get("ayrinti").cloned().unwrap_or_else(|| json!({})),
            ],
        )
        .unwrap();
    };
    // d1: kararı beklenen portal talebi (süresi geçmiş, yeni), cevabı beklenen banka (süresi var), düşmek üzere taşınmaz,
    // uygulanmış araç (uzak tarih), eski tür talep, yıllar önce yanıtsız kalmış maaş (eski bekleyiş).
    ekle(d1, "t10:arac", "portal", "arac", "karar_bekleniyor", json!({"talep_no": 10, "talep": gun(9), "bekleme": "karar", "bek_bas": gun(9), "bek_son": gun(4), "ilk_gun": gun(9)}));
    ekle(d1, "s20:banka", "talepsiz", "banka", "cevap_bekleniyor", json!({"yazi": gun(6), "yazi_sayisi": 1, "tebligat": 3, "teblig": 3, "cevap": 1,
        "bekleme": "cevap", "bek_bas": gun(5), "bek_son": gun(-5), "ilk_gun": gun(6),
        "ayrinti": {"tebligatlar": [{"muhatap": "A BANKASI", "sonuc": "edildi", "sonuc_gunu": gun(5), "cevap_no": 77, "cevap_tarihi": format!("{}T10:00:00", gun(2)), "cevap_sonucu": "var", "cevap_tutari": 125050},
                                    {"muhatap": "B BANKASI", "sonuc": "edildi", "sonuc_gunu": gun(5)}, {"muhatap": "C BANKASI", "sonuc": "edildi", "sonuc_gunu": gun(5)}]}}));
    ekle(d1, "s30:tasinmaz", "talepsiz", "tasinmaz", "tamam", json!({"yazi": gun(340), "yazi_sayisi": 1, "cevap": 1, "ilk_gun": gun(340),
        "ayrinti": {"konular": ["İZMİR / BORNOVA / ERZENE / 1234/5"], "islem_sonucu": "yapildi", "haciz_gunu": gun(335), "cevaplar": [{"no": 31, "tarih": format!("{}T09:00:00", gun(335))}]}}));
    ekle(d1, "s40:arac", "talepsiz", "arac", "tamam", json!({"yazi": gun(30), "yazi_sayisi": 1, "ilk_gun": gun(30),
        "ayrinti": {"konular": ["35 ABC 123"], "islem_sonucu": "uygulandi", "haciz_gunu": gun(30)}}));
    ekle(d1, "e50:genel", "eski", "genel", "talep_var", json!({"talep_no": 50, "talep": gun(900), "ilk_gun": gun(900)}));
    ekle(d1, "s60:maas", "talepsiz", "maas", "cevap_bekleniyor", json!({"yazi": gun(800), "yazi_sayisi": 1, "tebligat": 1, "teblig": 1,
        "bekleme": "cevap", "bek_bas": gun(795), "bek_son": gun(785), "ilk_gun": gun(800), "ayrinti": {"tebligatlar": [{"muhatap": "ESKİ İŞVEREN LTD", "sonuc": "edildi"}]}}));
    // d2 (itirazlı): reddedilen talep. d3 (rolümüz yok): listede görünmez.
    ekle(d2, "t70:banka", "portal", "banka", "reddedildi", json!({"talep_no": 70, "talep": gun(20), "karar": "ret", "karar_gunu": gun(18), "ilk_gun": gun(20),
        "ayrinti": {"gerekce": "Borçlu hakkında tedbir kararı bulunduğundan"}}));
    ekle(d3, "s80:sgk", "talepsiz", "sgk", "tamam", json!({"yazi": gun(10), "yazi_sayisi": 1, "ilk_gun": gun(10)}));

    let q = |ek: &[(&str, &str)]| -> HashMap<String, String> {
        [("birim", "Haciz Listesi Denemesi")].iter().chain(ek.iter()).map(|(a, b)| (a.to_string(), b.to_string())).collect()
    };
    // Tümü: yedi zincir, iki dosya; rolsüz dosyanın zinciri yok. Dosyanın zincirleri art arda, ilk güne göre.
    let l = haciz_listesi(c, &q(&[]), bugun).unwrap();
    assert_eq!((&l["toplam"], &l["dosya_sayisi"], &l["gorunum"]), (&json!(7), &json!(2), &json!("tumu")), "{l}");
    assert!(l["rol_disi"].as_i64().unwrap() >= 1);
    let satirlar = l["satirlar"].as_array().unwrap().clone();
    let bul = |anahtar_konu: &str, grup: &str| -> Value {
        satirlar.iter().find(|s| s["grup"] == grup && (anahtar_konu.is_empty() || s["alan"][1]["m"].as_str().unwrap_or("").contains(anahtar_konu))).cloned().unwrap_or(Value::Null)
    };
    let sayim = |l: &Value, k: &str| -> HashMap<String, i64> {
        l["secenekler"][k].as_array().unwrap().iter().map(|o| (o["deger"].as_str().unwrap().to_string(), o["adet"].as_i64().unwrap())).collect()
    };
    let g = sayim(&l, "grup");
    assert_eq!(
        (g.get("karar"), g.get("islem"), g.get("uzere"), g.get("var"), g.get("talep"), g.get("red")),
        (Some(&1), Some(&2), Some(&1), Some(&1), Some(&1), Some(&1)),
        "{g:?}"
    );
    assert_eq!(satirlar[0]["dosya_no"], "2026/901");
    assert_eq!(satirlar[0]["grup"], "talep", "dosyanın zincirleri ilk güne göre: en eski önce");
    // Hücreler: banka (cevap oranı ve hesap bildiren banka), taşınmaz (son gün, düşmek üzere), ret gerekçesi.
    let banka = bul("A BANKASI", "islem");
    assert_eq!(banka["alan"][0]["m"], "Banka");
    assert_eq!(banka["alan"][3]["m"], "3 tebligat: 3 tebliğ");
    assert_eq!(banka["alan"][4]["m"], "1/3 cevap · 1 bankada hesap var (1.250,50 TL)", "{banka}");
    assert_eq!(banka["alan"][4]["ton"], "iyi");
    let tasinmaz = bul("ERZENE", "uzere");
    assert_eq!(tasinmaz["alan"][5]["m"], json!((bugun - chrono::Duration::days(335)).checked_add_months(Months::new(12)).unwrap().format("%d.%m.%Y").to_string()));
    assert_eq!((&tasinmaz["alan"][5]["ton"], &tasinmaz["alan"][4]["m"].as_str().map(|m| m.starts_with("Tapu: şerh işlendi"))), (&json!("uyari"), &Some(true)));
    assert_eq!(bul("35 ABC 123", "var")["alan"][4]["m"], "Haciz uygulandı");
    let red = bul("", "red");
    assert_eq!((&red["istek"], &red["dosya_no"]), (&json!("durmus"), &json!("2026/902")), "itirazlı dosyanın zinciri görünür; istek atılmaz");
    assert!(red["alan"][4]["m"].as_str().unwrap().starts_with("Ret gerekçesi: Borçlu hakkında tedbir"));
    let talep_gunu = (bugun - chrono::Duration::days(20)).format("%d.%m.%Y").to_string();
    let karar_gunu = (bugun - chrono::Duration::days(18)).format("%d.%m.%Y").to_string();
    assert_eq!((&red["alan"][2]["m"], &red["alan"][2]["ton"]), (&json!(format!("{talep_gunu} → Ret {karar_gunu}")), &json!("kritik")));
    // Süzgeçler: tür grubu, kart (grup), sütun (talep / karar), yazı ile konu; sıralama.
    assert_eq!(haciz_listesi(c, &q(&[("tg", "banka")]), bugun).unwrap()["toplam"], 2);
    assert_eq!(haciz_listesi(c, &q(&[("grup", "uzere")]), bugun).unwrap()["toplam"], 1);
    assert_eq!(haciz_listesi(c, &q(&[("talep", "ret")]), bugun).unwrap()["toplam"], 1);
    assert_eq!(haciz_listesi(c, &q(&[("talep", "yok")]), bugun).unwrap()["toplam"], 4, "talepsiz zincirler");
    let l3 = haciz_listesi(c, &q(&[("sirala", "talep"), ("yon", "azalan")]), bugun).unwrap();
    assert_eq!(l3["satirlar"][0]["grup"], "karar", "talep gününe göre: en yeni talep önce; talepsizler sonda");
    assert_eq!(haciz_listesi(c, &q(&[("konu", "abc")]), bugun).unwrap()["toplam"], 1);
    assert_eq!(haciz_listesi(c, &q(&[("grup", "!talep")]), bugun).unwrap()["toplam"], 6);
    let l2 = haciz_listesi(c, &q(&[("sirala", "son_gun"), ("yon", "artan")]), bugun).unwrap();
    assert_eq!(l2["satirlar"][0]["grup"], "uzere", "son günü en yakın olan önce; son günü olmayanlar sonda");
    assert_eq!(sayim(&l, "tg").get("maas"), Some(&1));
    // Bekleyen süreler: karar (süresi geçti), cevap (süresi içinde), haczin düşmesi, eski bekleyiş. Görünüm çubuğundaki
    // sayı eski bekleyişi saymaz. Sıra: en çok geciken önce.
    let b = haciz_listesi(c, &q(&[("gorunum", "bekleyen")]), bugun).unwrap();
    assert_eq!((&b["toplam"], &b["gorunum"]), (&json!(4), &json!("bekleyen")), "{b}");
    let bg = sayim(&b, "grup");
    assert_eq!((bg.get("gecikti"), bg.get("surede"), bg.get("dusme"), bg.get("eski")), (Some(&1), Some(&1), Some(&1), Some(&1)), "{bg:?}");
    let adet = |l: &Value, kod: &str| l["gorunumler"].as_array().unwrap().iter().find(|x| x["kod"] == kod).unwrap()["adet"].clone();
    assert!(adet(&haciz_listesi(c, &HashMap::new(), bugun).unwrap(), "tumu").as_i64().unwrap() >= 7);
    let bs = b["satirlar"].as_array().unwrap();
    assert_eq!((&bs[0]["grup"], &bs[1]["grup"]), (&json!("eski"), &json!("gecikti")));
    let acik = haciz_listesi(c, &q(&[("gorunum", "bekleyen"), ("grup", "!eski")]), bugun).unwrap();
    assert_eq!(acik["toplam"], 3, "arayüzün açılıştaki süzgeci: eski bekleyişler hariç");
    let karar = acik["satirlar"].as_array().unwrap().iter().find(|s| s["grup"] == "gecikti").unwrap().clone();
    assert_eq!((&karar["alan"][2]["m"], &karar["alan"][5]["m"], &karar["alan"][5]["ton"]), (&json!("Karar (tensip)"), &json!("4 gün geçti"), &json!("kritik")), "{karar}");
    assert_eq!(karar["alan"][6]["m"], json!((bugun - chrono::Duration::days(2)).format("%d.%m.%Y").to_string()), "son kontrol: evrak listesinin alındığı gün");
    let dusme = acik["satirlar"].as_array().unwrap().iter().find(|s| s["grup"] == "dusme").unwrap().clone();
    let haciz = bugun - chrono::Duration::days(335);
    let kalan = (haciz_son_gunu(haciz).unwrap() - bugun).num_days();
    assert_eq!((&dusme["alan"][2]["m"], &dusme["alan"][5]["m"]), (&json!("Haczin düşmesi"), &json!(format!("{kalan} gün"))), "{dusme}");
    assert_eq!(haciz_listesi(c, &q(&[("gorunum", "bekleyen"), ("beklenen", "cevap")]), bugun).unwrap()["toplam"], 2);
    // Dosya kartı: dosyanın adımları en yenisi üstte; muhatap başına tebligat ve cevap, beklenen süre, ret gerekçesi.
    let k = dosya_ayrintisi(c, d1, bugun).unwrap();
    let zs = k["zincirler"].as_array().unwrap();
    assert_eq!((zs.len(), &zs[0]["tur_adi"], &zs[5]["grup"]), (6, &json!("Banka"), &json!("talep")), "{k}");
    assert_eq!((&zs[0]["bekleme"]["ad"], &zs[0]["bekleme"]["kalan"], &zs[0]["bekleme"]["grup_etiket"]), (&json!("Cevap"), &json!("5 gün"), &json!("Süresi içinde")));
    let tb = zs[0]["tebligatlar"].as_array().unwrap();
    assert_eq!((tb.len(), &tb[0]["muhatap"], &tb[0]["hesap"], &tb[1]["cevap"]), (3, &json!("A BANKASI"), &json!(true), &json!("")));
    assert!(tb[0]["cevap"].as_str().unwrap().ends_with(": hesap var (1.250,50 TL)") && tb[0]["sonuc"].as_str().unwrap().starts_with("tebliğ edildi"), "{}", tb[0]);
    assert_eq!(k["kontrol"], json!((bugun - chrono::Duration::days(2)).format("%d.%m.%Y").to_string()));
    let k2 = dosya_ayrintisi(c, d2, bugun).unwrap();
    assert_eq!((&k2["zincirler"][0]["gerekce"], &k2["zincirler"][0]["ton"], &k2["zincirler"][0]["bekleme"]), (&json!("Borçlu hakkında tedbir kararı bulunduğundan"), &json!("kritik"), &Value::Null));
    assert_eq!(dosya_ayrintisi(c, d3, bugun).unwrap()["zincirler"].as_array().unwrap().len(), 1, "rolümüz bilinmese de kayıtlı adım kartta görünür");
    assert!(dosya_ayrintisi(c, -1, bugun).unwrap()["zincirler"].as_array().unwrap().is_empty());
    // Kapsam (süzgeçteki satırların dosyaları): tekil ve listedeki sırayla.
    assert_eq!(dosya_kimlikleri(c, &q(&[]), bugun).unwrap(), vec![d1, d2]);
    assert_eq!(dosya_kimlikleri(c, &q(&[("grup", "red")]), bugun).unwrap(), vec![d2]);
    assert_eq!(dosya_kimlikleri(c, &q(&[("gorunum", "bekleyen"), ("grup", "!eski")]), bugun).unwrap(), vec![d1]);
    // Portaldan gönderilen talep (vekil sunucuda yakalanır, 07.12.2026): evrak listesi alınmadan Taleplerim'de görünür.
    let g = crate::portal_talep::Gonderim {
        uyap_dosya_id: "hl-2026/901".into(),
        kisi_kurum_id: None,
        grup: "1".into(),
        konu: "Tebligat Masrafının Yatırılması".into(),
        mesaj: "Evrak gönderildi.".into(),
    };
    let imza_once = crate::icra_taleplerim::imza(c).unwrap();
    crate::portal_talep::kaydet(c, d1, &g, "deneme").unwrap();
    assert_ne!(crate::icra_taleplerim::imza(c).unwrap(), imza_once, "portal talebi imzayı değiştirir (ekran yenilenir)");
    let t = haciz_listesi(c, &q(&[("gorunum", "talep"), ("kaynak", "portal")]), bugun).unwrap();
    assert_eq!(t["toplam"], 1, "{t}");
    let metin = t["satirlar"][0].to_string();
    assert!(metin.contains("Tebligat talebi") && metin.contains("Tebligat Masrafının Yatırılması") && metin.contains("2026/901"), "{metin}");
    let a = |l: &Value, k: &str| -> String {
        let i = crate::icra_taleplerim::SUTUNLAR.iter().position(|s| s.k == k).unwrap();
        l["satirlar"][0]["alan"][i]["m"].as_str().unwrap_or("").to_string()
    };
    assert_eq!(a(&t, "gonderen"), "deneme", "gönderen: vekil sunucudaki hesap");

    // Sonuçlananlar ve personel raporu (08.12.2026). Elle tamamlama işaretleyeni kaydeder.
    let anahtar = t["satirlar"][0]["a"].as_str().unwrap().to_string();
    crate::icra_taleplerim::tamam_yaz(c, &anahtar, d1, false, "personel@buro").unwrap();
    let t = haciz_listesi(c, &q(&[("gorunum", "talep"), ("grup", "tamam")]), bugun).unwrap();
    assert_eq!(t["toplam"], 1, "{t}");
    assert_eq!((a(&t, "tamamlayan"), a(&t, "sonuc")), ("personel".to_string(), "Elle tamamlandı".to_string()));
    assert!(t["talep"]["personeller"].as_array().unwrap().iter().any(|p| p == "personel"), "{}", t["talep"]);
    // Kararı okunmuş portal haciz talebi (d2, ret) "Sonuçlandı" grubunda; talep sayısına girmez.
    let s = haciz_listesi(c, &q(&[("gorunum", "talep"), ("grup", "sonuc")]), bugun).unwrap();
    assert_eq!(s["toplam"], 1, "{s}");
    assert_eq!(a(&s, "sonuc"), "Ret");
    // Genel talepler: hesaba aktarma dekontla, avans iadesi yalnız tensiple sonuçlanır.
    for (no, tur, aciklama, gun_once) in [
        (9001, "Avukat Portal Genel Talebi", "Borçlu Tarafından Yapılan Ödemelerin Hesaba Aktarılması, ", 5),
        (9002, "Avukat Portal Genel Talebi", "Dosyadaki Avansın İadesi, ", 5),
        (9003, "Reddiyat Banka Ödeme Dekontu", "", 3),
    ] {
        let zaman = format!("{} 10:00", gun(gun_once));
        c.execute("INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi) VALUES ($1, $2, $3, $4, $5::text::timestamp)", &[&d1, &no, &tur, &aciklama, &zaman]).unwrap();
    }
    let genel = |c: &mut postgres::Client| -> Vec<(String, String)> {
        let l = haciz_listesi(c, &q(&[("gorunum", "talep"), ("tur", "genel"), ("kaynak", "uyap")]), bugun).unwrap();
        let i = |k: &str| crate::icra_taleplerim::SUTUNLAR.iter().position(|s| s.k == k).unwrap();
        let mut v: Vec<(String, String)> = l["satirlar"].as_array().unwrap().iter().map(|s| (s["alan"][i("konu")]["m"].as_str().unwrap().to_string(), s["grup"].as_str().unwrap().to_string())).collect();
        v.sort();
        v
    };
    let v = genel(c);
    assert_eq!(v.len(), 2, "{v:?}");
    assert!(v[0].0.starts_with("Borçlu") && v[0].1 == "sonuc", "hesaba aktarma dekontla sonuçlandı: {v:?}");
    assert!(v[1].0.starts_with("Dosyadaki Avans") && v[1].1 != "sonuc", "avans iadesi dekontla sonuçlanmaz: {v:?}");
    c.execute("INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi) VALUES ($1, 9004, 'Tensip Zaptı', '', $2::text::timestamp)", &[&d1, &format!("{} 10:00", gun(2))]).unwrap();
    assert_eq!(genel(c)[1].1, "sonuc", "avans iadesi tensiple sonuçlandı");
    // Rapor: bugün, personel seçili → yalnız onun işi (elle tamamladığı); herkes → bugün gönderilen ve sonuçlananlar.
    let gunu = bugun.format("%Y-%m-%d").to_string();
    let r = haciz_listesi(c, &q(&[("gorunum", "talep"), ("rapor_bas", gunu.as_str()), ("rapor_son", gunu.as_str()), ("personel", "personel")]), bugun).unwrap();
    assert_eq!((r["toplam"].clone(), r["talep"]["rapor"]["tamamlanan"].clone(), r["talep"]["rapor"]["gonderilen"].clone()), (json!(1), json!(1), json!(0)), "{}", r["talep"]);
    let r = haciz_listesi(c, &q(&[("gorunum", "talep"), ("rapor_bas", gunu.as_str()), ("personel", "deneme")]), bugun).unwrap();
    assert_eq!((r["toplam"].clone(), r["talep"]["rapor"]["gonderilen"].clone()), (json!(1), json!(1)), "{}", r["talep"]);
    // Görünme süresi (büro ayarı): 10 gün → 18 gün önceki ret görünmez; rapor 20 gün öncesinden başlarsa görünür.
    crate::icra_taleplerim::ayar_yaz(c, &json!({"sonuc_gun": 10})).unwrap();
    assert_eq!(haciz_listesi(c, &q(&[("gorunum", "talep"), ("grup", "sonuc"), ("tur", "banka")]), bugun).unwrap()["toplam"], 0);
    let r = haciz_listesi(c, &q(&[("gorunum", "talep"), ("rapor_bas", gun(20).as_str()), ("tur", "banka")]), bugun).unwrap();
    assert_eq!(r["toplam"], 1, "{}", r["talep"]);
    assert!(crate::icra_taleplerim::ayar_yaz(c, &json!({"sonuc_gun": 0})).is_err());
    // Excel: süzgeçteki bütün satırlar; raporda "Rapordaki iş" sütunu.
    let x = talep_excel(c, &q(&[("rapor_bas", gunu.as_str()), ("personel", "personel")]), bugun).unwrap();
    assert!(x.starts_with(b"PK"), "xlsx (zip) değil");
    // Alacaklı vekili görünmediğimiz dosya (d3): bizim gönderdiğimiz talep Taleplerim'de görünür, karşı tarafın
    // (eşlenmeyen) portal talebi görünmez; öteki görünümlere girmez.
    c.execute("INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi) VALUES ($1, 9101, 'Avukat Portal Genel Talebi', 'Karşı Taraf Talebi, ', $2::text::timestamp)", &[&d3, &format!("{} 10:00", gun(10))]).unwrap();
    let g3 = crate::portal_talep::Gonderim { uyap_dosya_id: "hl-2026/903".into(), kisi_kurum_id: None, grup: "2".into(), konu: "Dosya Hesabının Yapılması".into(), mesaj: String::new() };
    crate::portal_talep::kaydet(c, d3, &g3, "deneme").unwrap();
    let r = haciz_listesi(c, &q(&[("gorunum", "talep"), ("dosya_no", "2026/903")]), bugun).unwrap();
    let m = r["satirlar"].to_string();
    assert_eq!(r["toplam"], 1, "{m}");
    assert!(m.contains("Dosya Hesabının Yapılması") && !m.contains("Karşı Taraf"), "{m}");
    assert!(!dosya_kimlikleri(c, &q(&[]), bugun).unwrap().contains(&d3), "rol dışı dosya Tümü'ye girmez");
    c.execute("DELETE FROM evrak WHERE dosya_id = $1 AND birim_evrak_no = 9101", &[&d3]).unwrap();
    c.execute("DELETE FROM buro_ayar WHERE anahtar = 'taleplerim'", &[]).unwrap();
    c.execute("DELETE FROM evrak WHERE dosya_id = $1 AND birim_evrak_no BETWEEN 9001 AND 9004", &[&d1]).unwrap();
    c.execute("DELETE FROM talep_tamam WHERE dosya_id = $1", &[&d1]).unwrap();
    c.execute("DELETE FROM haciz_talebi_gonderim WHERE kalem = 'portal'", &[]).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%d.%m.%Y").unwrap()
    }

    #[test]
    fn maas_cevabi_isveren_tebligatina_baglanir() {
        // İşverene tebliğ edildi, "Maaş Bilgisi Evrakı" barkodsuz geldi: işveren satırı cevaplı sayılır.
        let v = json!({"tebligatlar": [{"muhatap": "X İNŞAAT A.Ş.", "gun": "2026-11-10", "sonuc": "edildi", "sonuc_gunu": "2026-11-12", "cevap_no": null}],
                       "cevaplar": [{"evrak_no": 40, "tarih": "2026-11-16T10:00:00"}]});
        let a = ayrinti_coz(&v, "maas");
        assert!(a.tebligatlar[0].cevapli);
        assert_eq!(a.tebligatlar[0].cevap_gunu, Some(g("16.11.2026")));
        // Bankada barkodsuz cevap tebligata bağlanmaz (bankalar ayrı ayrı cevap verir).
        assert!(!ayrinti_coz(&v, "banka").tebligatlar[0].cevapli);
        // Cevap yoksa maaşta da bekleniyor.
        let bos = json!({"tebligatlar": v["tebligatlar"].clone(), "cevaplar": []});
        assert!(!ayrinti_coz(&bos, "maas").tebligatlar[0].cevapli);
    }

    fn ham(kaynak: &str, kalem: &str, durum: &str) -> Ham {
        Ham { id: 1, dosya: 7, kaynak: kaynak.into(), kalem: kalem.into(), durum: durum.into(), bek_kesin: true, ayrinti: json!({}), ..Ham::default() }
    }

    fn dosya() -> DosyaBilgi {
        DosyaBilgi { birim: "İzmir 3. İcra Dairesi".into(), dosya_no: "2025/4411".into(), yil: 2025, sira_no: 4411, borclular: vec!["BORÇLU".into()], ..DosyaBilgi::default() }
    }

    fn m(s: &Satir, i: usize) -> &str {
        s.alan[i].metin.as_str()
    }

    /// Yedeğin GEÇİCİ kopyasında (canlıda değil) listenin sayıları ve süresi. Bekleyen şemalar kopyaya uygulanır,
    /// zincirler yeniden hesaplanır. Yalnız sayılar yazdırılır (ad, dosya no yok).
    /// `CU_KOPYA_PG="host=127.0.0.1 port=54555 user=postgres dbname=kopya" cargo test --lib icra_haciz_liste::tests::gercek_kopya_liste -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_kopya_liste() {
        let url = std::env::var("CU_KOPYA_PG").expect("CU_KOPYA_PG verilmeli");
        assert!(url.contains("dbname=kopya"), "yalnız geçici kopyaya bağlanılır");
        let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
        println!("uygulanan şema sayısı: {}", crate::veritabani::sema_uygula(&mut c).unwrap());
        println!("rol işaretleri ve dosya bağları: {:?}", crate::icra_bag::gerekirse_geri_doldur(&mut c).map(|o| o.map(|x| x.eklenen)));
        let bugun = chrono::Local::now().date_naive();
        println!("zincir hesabı: {:?}", crate::icra_haciz_kayit::zincirleri_guncelle(&mut c, None, bugun).unwrap());
        let q = |ek: &[(&str, &str)]| -> HashMap<String, String> { ek.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() };
        let say = |l: &Value, k: &str| -> String {
            l["secenekler"][k].as_array().unwrap().iter().map(|o| format!("{} {}", o["deger"].as_str().unwrap(), o["adet"])).collect::<Vec<_>>().join(", ")
        };
        let t0 = std::time::Instant::now();
        let l = haciz_listesi(&mut c, &q(&[]), bugun).unwrap();
        println!("TÜMÜ: {} satır, {} dosya | rolümüz olmayan dosyalardaki zincir {} | süre {:.2} sn", l["toplam"], l["dosya_sayisi"], l["rol_disi"], t0.elapsed().as_secs_f32());
        println!("  gruplar: {}", say(&l, "grup"));
        println!("  tür grupları: {}", say(&l, "tg"));
        println!("  türler: {}", say(&l, "tur"));
        println!("  talep / karar: {}", say(&l, "talep"));
        println!("  daire kümeleri: {}", say(&l, "kume"));
        let k = satirlari_oku(&mut c, bugun).unwrap();
        let mut istek: std::collections::BTreeMap<&str, HashSet<i64>> = Default::default();
        for s in &k.tumu {
            istek.entry(if s.istek.is_empty() { "istek atılır" } else { s.istek }).or_default().insert(s.dosya);
        }
        println!("  dosyaların istek durumu: {:?}", istek.iter().map(|(a, b)| (*a, b.len())).collect::<Vec<_>>());
        let konulu = k.tumu.iter().filter(|s| !s.alan[1].metin.is_empty()).count();
        let son_gunlu = k.tumu.iter().filter(|s| s.alan[5].sayi.is_some()).count();
        println!("  konusu görünen satır: {konulu} | son günü hesaplanan: {son_gunlu} (yaklaşık: {})", k.tumu.iter().filter(|s| s.alan[5].metin.starts_with('≈')).count());
        let t1 = std::time::Instant::now();
        let b = haciz_listesi(&mut c, &q(&[("gorunum", "bekleyen")]), bugun).unwrap();
        println!("BEKLEYEN SÜRELER: {} satır, {} dosya | süre {:.2} sn", b["toplam"], b["dosya_sayisi"], t1.elapsed().as_secs_f32());
        println!("  gruplar: {}", say(&b, "grup"));
        println!("  beklenen: {}", say(&b, "beklenen"));
        let a = haciz_listesi(&mut c, &q(&[("gorunum", "bekleyen"), ("grup", "!eski")]), bugun).unwrap();
        println!("  açılışta (eski bekleyişler hariç): {} satır, {} dosya | beklenen: {}", a["toplam"], a["dosya_sayisi"], say(&a, "beklenen"));
        println!("  görünüm çubuğu: {}", l["gorunumler"]);
        let idler = dosya_kimlikleri(&mut c, &q(&[("gorunum", "bekleyen"), ("grup", "!eski")]), bugun).unwrap();
        let t = crate::icra_haciz_indir::tahmin(&mut c, &idler, crate::icra_haciz_indir::Secenek { banka_cevabi: false, konu: false, kesinlesme: true }, bugun).unwrap();
        println!("  bu dosyalar için “Haciz durumu…” tahmini: dosya {} | işlenecek {} | belge {} | istek {} | süre {} sn | kapsam dışı {}",
                 t["dosya"], t["islenecek"], t["belge"], t["istek"], t["sure_sn"], t["kapsam_disi"]);
    }

    #[test]
    fn adlar_ve_gruplar() {
        assert_eq!((tur_adi("arac"), tur_adi("ihbarname_89_2"), tur_adi("bilinmeyen")), ("Araç", "89/2 ihbarnamesi", "Diğer"));
        assert_eq!((tur_grubu("sgk"), tur_grubu("maas"), tur_grubu("alacak"), tur_grubu("ihbarname_89_2")), ("maas", "maas", "diger", "banka"));
        // Düzen, görünümün bütün sütunlarını ve beş ortak sütunu tam bir kez içerir.
        for g in [Gorunum::Tumu, Gorunum::Bekleyen] {
            let mut beklenen: Vec<&str> = g.sutunlar().iter().map(|s| s.k).chain(["birim", "dosya_no", "borclu", "alacakli", "grup"]).collect();
            let mut duzen = g.duzen().to_vec();
            beklenen.sort_unstable();
            duzen.sort_unstable();
            assert_eq!(duzen, beklenen);
        }
        // Sütun anahtarları ortak süzgeç anahtarlarıyla ve sorgu parametreleriyle çakışmaz.
        for s in TUMU.iter().chain(BEKLEYEN.iter()) {
            assert!(!ORTAK.iter().any(|o| o.0 == s.k), "{}", s.k);
            assert!(!["gorunum", "sira", "sirala", "yon", "sayfa", "boyut", "liste", "acilis_bas", "acilis_son"].contains(&s.k), "{}", s.k);
        }
        assert_eq!(haciz_son_gunu(g("28.11.2025")), Some(g("28.11.2026")));
        assert_eq!(haciz_son_gunu(g("29.02.2024")), Some(g("28.02.2025")));
    }

    #[test]
    fn talep_ve_karar_adimlari() {
        let bugun = g("29.11.2026");
        // Kararı beklenen portal talebi.
        let mut h = ham("portal", "tasinmaz", "karar_bekleniyor");
        h.talep = Some(g("20.11.2026"));
        h.talep_no = Some(15);
        h.bekleme = Some("karar".into());
        h.bek_bas = Some(g("20.11.2026"));
        h.bek_son = Some(g("25.11.2026"));
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 0), m(&s, 2), s.alan[2].ton, m(&s, 3)), ("karar", "Taşınmaz", "20.11.2026 → karar bekleniyor (9 gündür)", "bekle", ""));
        assert_eq!(s.alan[2].deger, vec!["bekleniyor".to_string()]);
        assert!(s.alan[2].ek.contains("evrak no 15") && s.alan[2].sayi.is_some());
        let b = b.expect("kararı beklenen talep bekleyen sürelerdedir");
        assert_eq!((b.grup, m(&b, 2), m(&b, 3), m(&b, 4), m(&b, 5), b.alan[5].sayi), ("gecikti", "Karar (tensip)", "20.11.2026", "25.11.2026", "4 gün geçti", Some(-4)));
        // Reddedilen talep: gerekçe sonuçta; bekleyen değildir.
        let mut h = ham("portal", "banka", "reddedildi");
        h.karar = Some("ret".into());
        h.karar_gunu = Some(g("02.06.2026"));
        h.ayrinti = json!({"gerekce": "Borçlu hakkında tedbir kararı"});
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 2), s.alan[2].ton, m(&s, 4)), ("red", "Ret 02.06.2026", "kritik", "Ret gerekçesi: Borçlu hakkında tedbir kararı"));
        assert!(b.is_none());
        // Kabul edilmiş, işlemi beklenen talep; kısmen kabulde süre kesin değildir.
        let mut h = ham("portal", "arac", "islem_bekleniyor");
        h.karar = Some("kismen".into());
        h.karar_gunu = Some(g("26.11.2026"));
        h.bekleme = Some("islem".into());
        h.bek_bas = Some(g("26.11.2026"));
        h.bek_son = Some(g("03.12.2026"));
        h.bek_kesin = false;
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 2), m(&s, 3)), ("islem", "Kısmen kabul 26.11.2026", "Bekleniyor (3 gündür)"));
        // Karar talep günündeyse günü yinelenmez.
        h.talep = Some(g("26.11.2026"));
        assert_eq!(m(&satir_kur(&h, &dosya(), bugun).0, 2), "26.11.2026 → Kısmen kabul");
        let b = b.unwrap();
        assert_eq!((b.grup, m(&b, 2), m(&b, 5)), ("belirsiz", "İşlem / yazı", "4 gün"));
        // Eski tür talep ve talepsiz zincir.
        let mut h = ham("eski", "genel", "talep_var");
        h.talep = Some(g("01.02.2021"));
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 0), m(&s, 2), s.tg), ("talep", "Genel talep", "01.02.2021 → eski tür talep", "diger"));
        assert!(b.is_none() && s.alan[2].deger == vec!["eski".to_string()]);
        let s = satir_kur(&ham("talepsiz", "sgk", "tamam"), &dosya(), bugun).0;
        assert_eq!((m(&s, 2), s.alan[2].deger.clone(), s.alan[2].sayi), ("", vec!["yok".to_string()], None));
    }

    #[test]
    fn banka_ve_maas() {
        let bugun = g("29.11.2026");
        let mut h = ham("talepsiz", "banka", "cevap_bekleniyor");
        h.yazi_gunu = Some(g("10.11.2026"));
        h.yazi_sayisi = 1;
        (h.tebligat, h.teblig, h.iade, h.cevap) = (5, 3, 1, 2);
        h.bekleme = Some("cevap".into());
        h.bek_bas = Some(g("12.11.2026"));
        h.bek_son = Some(g("22.11.2026"));
        h.ayrinti = json!({"muhatap_beklenen": 6, "tebligatlar": [
            {"muhatap": "A BANKASI", "sonuc": "edildi", "sonuc_gunu": "2026-11-12", "cevap_no": 9, "cevap_tarihi": "2026-11-15T10:00:00"},
            {"muhatap": "B BANKASI", "sonuc": "iade"}, {"muhatap": "C BANKASI", "sonuc": "yolda"}]});
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 1), m(&s, 3), s.alan[3].ton), ("islem", "A BANKASI, B BANKASI +1", "5 tebligat: 3 tebliğ, 1 iade, 1 sonuç bekliyor (6 muhataptan)", "kritik"));
        assert_eq!((m(&s, 4), s.alan[4].ton), ("2/5 cevap", "bekle"));
        assert!(s.alan[3].ek.contains("A BANKASI: tebliğ edildi 12.11.2026; cevap 15.11.2026") && s.alan[3].ek.contains("B BANKASI: iade döndü"), "{}", s.alan[3].ek);
        assert_eq!(b.unwrap().grup, "gecikti");
        // Cevapların hepsi okundu, hesap yok; hepsi geldi.
        let mut h = ham("talepsiz", "banka", "tamam");
        (h.tebligat, h.teblig, h.cevap) = (2, 2, 2);
        h.ayrinti = json!({"tebligatlar": [{"muhatap": "A", "sonuc": "edildi", "cevap_no": 1, "cevap_sonucu": "yok"}, {"muhatap": "B", "sonuc": "edildi", "cevap_no": 2, "cevap_sonucu": "yok"}]});
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 4), s.alan[4].ton, m(&s, 5)), ("var", "2/2 cevap · hesap yok", "notr", "süresiz"));
        assert!(b.is_none());
        // Maaş: kamu işveren (KEP), cevap yok; tebligatı çıkmamış yazı.
        let mut h = ham("talepsiz", "maas", "cevap_bekleniyor");
        h.kep = true;
        h.yazi_gunu = Some(g("20.11.2026"));
        h.yazi_sayisi = 1;
        let (s, _) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((m(&s, 3), m(&s, 4), s.tg), ("KEP ile gönderildi 20.11.2026", "Cevap yok", "maas"));
        let mut h = ham("talepsiz", "maas", "tebligat_bekleniyor");
        h.yazi_gunu = Some(g("20.11.2026"));
        h.yazi_sayisi = 1;
        let (s, _) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((m(&s, 3), s.alan[3].ton, s.grup), ("Yazı 20.11.2026; tebligat çıkmadı", "bekle", "islem"));
    }

    #[test]
    fn son_gun_ve_dusme() {
        let bugun = g("29.11.2026");
        // Araç: haciz günü belgeden; bir yıl sonrası son gündür (o gün dahil).
        let mut h = ham("talepsiz", "arac", "tamam");
        h.yazi_gunu = Some(g("28.11.2025"));
        h.yazi_sayisi = 1;
        h.ayrinti = json!({"konular": ["35 ABC 123"], "islem_sonucu": "uygulandi", "haciz_gunu": "2025-11-29"});
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 3), m(&s, 5), s.alan[5].ton), ("uzere", "Mahrumiyet eklendi 29.11.2025", "29.11.2026", "uyari"), "son gün bugün: hâlâ geçerli");
        let b = b.expect("düşmek üzere olan haciz bekleyen sürelerdedir");
        assert_eq!((b.grup, m(&b, 2), m(&b, 3), m(&b, 4), m(&b, 5)), ("dusme", "Haczin düşmesi", "29.11.2025", "29.11.2026", "bugün"));
        h.ayrinti = json!({"islem_sonucu": "uygulandi", "haciz_gunu": "2025-11-28"});
        let (s, b) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, s.alan[5].ton), ("dustu", "kritik"));
        assert!(b.is_none(), "düşmüş haciz beklenen süre değildir");
        // Taşınmaz: belge okunmadıysa tapu cevabının günü yaklaşık değerdir.
        let mut h = ham("talepsiz", "tasinmaz", "tamam");
        h.yazi_gunu = Some(g("01.03.2026"));
        h.yazi_sayisi = 1;
        h.cevap = 1;
        h.ayrinti = json!({"cevaplar": [{"no": 5, "tarih": "2026-03-04T11:00:00"}]});
        let (s, _) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 4), m(&s, 5)), ("var", "Tapu cevabı 04.03.2026", "≈ 04.03.2027"));
        assert!(s.alan[5].ek.contains("yaklaşık"));
        // Belgesi okunmamış araç ve kaldırılan haciz.
        let mut h = ham("talepsiz", "arac", "islem_yapildi");
        h.yazi_gunu = Some(g("01.03.2026"));
        h.yazi_sayisi = 3;
        let (s, _) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 3), m(&s, 4), m(&s, 5)), ("okunmadi", "Mahrumiyet evrakı 01.03.2026 (+2)", "Belge okunmadı", ""));
        let mut h = ham("talepsiz", "alacak", "kaldirildi");
        h.yazi_gunu = Some(g("01.03.2026"));
        h.yazi_sayisi = 1;
        h.ayrinti = json!({"yazilar": [{"no": 1, "tarih": "2026-03-01T10:00:00", "tur": "Dosya Alacağına Haciz Ekleme Evrakı", "adim": "islem"},
                                      {"no": 2, "tarih": "2026-09-17T10:00:00", "tur": "Dosya Alacağına Haciz Silme Evrakı", "adim": "kaldirma"}]});
        let (s, _) = satir_kur(&h, &dosya(), bugun);
        assert_eq!((s.grup, m(&s, 3), m(&s, 4)), ("kaldirildi", "Dosya alacağına haciz 01.03.2026", "Haciz kaldırıldı 17.09.2026"));
        assert!(s.alan[3].ek.contains("(kaldırma)"));
    }

    #[test]
    fn eski_bekleyis() {
        let bugun = g("29.11.2026");
        let mut h = ham("talepsiz", "maas", "cevap_bekleniyor");
        h.bekleme = Some("cevap".into());
        h.bek_bas = Some(g("01.02.2024"));
        h.bek_son = Some(g("11.02.2024"));
        assert_eq!(satir_kur(&h, &dosya(), bugun).1.unwrap().grup, "eski");
        // Başlangıcı tam eşikte olan gecikme hâlâ "süresi geçti"dir; bir gün eskisi "eski".
        h.bek_bas = Some(bugun - chrono::Duration::days(ESKI_BEKLEYIS_GUN));
        h.bek_son = Some(bugun - chrono::Duration::days(ESKI_BEKLEYIS_GUN - 10));
        assert_eq!(satir_kur(&h, &dosya(), bugun).1.unwrap().grup, "gecikti");
        h.bek_bas = Some(bugun - chrono::Duration::days(ESKI_BEKLEYIS_GUN + 1));
        assert_eq!(satir_kur(&h, &dosya(), bugun).1.unwrap().grup, "eski");
    }

    #[test]
    fn suzgec_ve_siralama() {
        let bugun = g("29.11.2026");
        let kur = |id: i64, kalem: &str, durum: &str, no: i32, ilk: &str| {
            let mut h = ham("talepsiz", kalem, durum);
            h.id = id;
            h.dosya = i64::from(no);
            h.ilk_gun = Some(g(ilk));
            h.yazi_gunu = Some(g(ilk));
            h.yazi_sayisi = 1;
            let mut d = dosya();
            d.sira_no = no;
            d.dosya_no = format!("2025/{no}");
            satir_kur(&h, &d, bugun).0
        };
        let satirlar = vec![kur(1, "sgk", "tamam", 20, "05.05.2026"), kur(2, "arac", "islem_yapildi", 10, "09.09.2026"), kur(3, "alacak", "tamam", 10, "01.01.2026")];
        let q = |ek: &[(&str, &str)]| -> HashMap<String, String> { ek.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() };
        // Yerleşik sıra: dosya no, sonra zincirin ilk günü.
        let (s, sayim) = suz(satirlar.clone(), &Filtre::oku(&q(&[]), &TUMU), Gorunum::Tumu);
        assert_eq!(s.iter().map(|x| x.zincir).collect::<Vec<_>>(), vec![3, 2, 1]);
        assert_eq!(sayim["grup"].get("var"), Some(&2));
        // Kodlu süzgeç, hariç süzgeci ve sayım (kutunun kendi süzgeci sayımına uygulanmaz).
        let (s, sayim) = suz(satirlar.clone(), &Filtre::oku(&q(&[("tur", "arac")]), &TUMU), Gorunum::Tumu);
        assert_eq!((s.len(), sayim["tur"].len(), sayim["grup"].get("var")), (1, 3, None));
        let (s, _) = suz(satirlar.clone(), &Filtre::oku(&q(&[("grup", "!okunmadi"), ("sirala", "talep"), ("yon", "azalan")]), &TUMU), Gorunum::Tumu);
        assert_eq!(s.len(), 2);
        let (s, _) = suz(satirlar, &Filtre::oku(&q(&[("dosya_no", "2025/10")]), &TUMU), Gorunum::Tumu);
        assert_eq!(s.len(), 2);
        assert_eq!((etiket(Gorunum::Tumu, "grup", "uzere"), etiket(Gorunum::Bekleyen, "grup", "eski"), etiket(Gorunum::Tumu, "talep", "yok")), ("Düşmek üzere".to_string(), "Eski kayıt".to_string(), "(talep yok)".to_string()));
    }
}
