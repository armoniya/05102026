//! Haciz sekmesi, "Haciz konabilir" görünümü (29.11.2026 gece; plan `Desktop\süreçler\haciz talebi takibi.md`, 4. aşamanın
//! kalanı). Satır, borçlu sorgusunda bulunan bir **varlıktır** (araç, taşınmaz hissesi, banka, işveren, alacaklı olduğu
//! dosya, SGK alacağı, posta çeki hesabı). **UYAP'a istek atmaz**; yalnız büro veritabanını okur.
//!
//! Kullanıcı isteği (29.11.2026): "Eski sorgu sonucu ile yeni sorgu sonucunu karşılaştırıp, haciz talepleri ve uygulanıp
//! uygulanmadığı kontrol edilsin." Bu yüzden her varlık için üç kaynak birlikte okunur:
//!   1. **Son sorgu** (borçlu + tür başına en yeni başarılı sorgu): varlık bugün var mı; araçta ve taşınmazda sorgunun
//!      kendi haciz kaydı (haczimizin günü, düşüp düşmediği, sırası: `sorgu_varlik`, kurallar orada).
//!   2. **Önceki sorgu** (aynı borçlu + tür için bir önceki başarılı sorgu): varlık yeni mi çıktı, artık yok mu; önceki
//!      sorguda görünen haczimiz yenisinde kayboldu mu.
//!   3. **Haciz adımları** (`haciz_zincir`; evrak listesi, tebligat kayıtları, okunan belgeler): bu varlık için talep,
//!      karar, işlem ve sonuç. Eşleşme: plaka; il / ilçe / mahalle / ada / parsel; banka adı (iki tarafta farklı
//!      yazılır: [`banka_anahtari`]); işveren unvanı; daire + dosya no.
//!
//! Durum grupları ([`GRUPLAR`]): haciz konabilir · yeniden haciz (düşmüş, kaldırılmış, reddedilmiş, tebligatı iade
//! dönmüş) · belirsiz (dosyada o türde haciz adımı var ama hangi varlığa ait olduğu belge okunmadığı için bilinmiyor:
//! "konabilir" DENMEZ; "Haciz durumu…" işi belgeyi okuyunca çözülür) · süreçte · hacizli · düşmek üzere · sorguda yok.
//!
//! Haczin düşmesi: araç ve taşınmazda haciz gününün bir yıl sonrası (o gün dahil); araçta yakalama şerhiyle korunan haciz
//! düşmez (`sorgu_varlik`teki kurallar; burada yeniden tanımlanmaz, sorgunun hesapladığı değerler okunur).
//!
//! Sınırlar (bilinerek): banka, maaş, alacak, SGK ve posta çekinde sorgu haczi göstermez; durum yalnız haciz
//! adımlarından çıkar. Dosyada birden çok borçlu varsa tür düzeyindeki "belirsiz" kararı dosyanın bütün borçlularına
//! uygulanır (adımın hangi borçluya ait olduğu belge okunmadan bilinmez).

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use postgres::GenericClient;

use crate::icra_dosyalar::ad_anahtari;
use crate::icra_haciz_belge::tasinmaz_anahtari;
use crate::icra_haciz_liste::{genis, gy, haciz_son_gunu, kod, sayi, tarih, tur_adi, tur_grubu, DosyaBilgi, Hucre, MuhatapOzeti, Satir, Sutun, ZincirOzeti, UZERE_GUN};
use crate::icra_sorgu_liste::kume_bul;
use crate::icra_tebligat::tr_kucuk;
use crate::sorgu_varlik::no_coz;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Durum grupları: (kod, kart adı, ton). Kart adları kısadır (1366 piksel genişlik).
pub const GRUPLAR: [(&str, &str, &str); 7] = [
    ("konabilir", "Haciz konabilir", "bilgi"),
    ("yeniden", "Yeniden haciz", "kritik"),
    ("belirsiz", "Belirsiz", "notr"),
    ("surecte", "Süreçte", "mor"),
    ("hacizli", "Hacizli", "iyi"),
    ("uzere", "Düşmek üzere", "uyari"),
    ("yok", "Sorguda yok", "notr"),
];

/// Görünümün açılışta gösterdiği gruplar (iş çıkaranlar); görünüm düğmesindeki sayı da bunlarındır.
pub const ACILIS_GRUPLARI: [&str; 2] = ["konabilir", "yeniden"];

/// Sütunlar. Anahtarlar ortak süzgeç anahtarlarıyla ve sorgu parametreleriyle (sira, sirala …) çakışmamalıdır.
pub static SUTUNLAR: [Sutun; 9] = [
    kod("tur", "Tür"),
    genis("konu", "Varlık"),
    genis("neden", "Neden / son adım"),
    sayi("hsira", "Sıra"),
    tarih("haciz", "Haciz günü"),
    tarih("son_gun", "Son gün"),
    kod("uyari", "Uyarı"),
    kod("degisim", "Önceki sorguya göre"),
    tarih("sorgu", "Sorgu günü"),
];

/// Ekrandaki sütun sırası (önemli olan solda: 1366 piksel genişlikte tablo yana kayar; gerçek veriyle ölçüldü: varlık ve
/// nedeni kaydırmadan görünür, durum grubu satır başındaki renk şeridinden de okunur).
pub static DUZEN: [&str; 14] = ["birim", "dosya_no", "borclu", "grup", "tur", "konu", "neden", "son_gun", "hsira", "uyari", "degisim", "sorgu", "haciz", "alacakli"];

pub fn degisim_etiketi(kod: &str) -> &'static str {
    match kod {
        "ilk" => "İlk sorgu",
        "yeni" => "Yeni çıktı",
        "ayni" => "Değişmedi",
        "kayboldu" => "Artık yok",
        "haciz_geldi" => "Haczimiz göründü",
        "haciz_gitti" => "Haczimiz kayboldu",
        _ => "(boş)",
    }
}

pub fn uyari_etiketi(kod: &str) -> &'static str {
    match kod {
        "sorguda_yok" => "Evrakta haciz var, sorguda yok",
        "evrak_yok" => "Sorguda haciz var, evrakta adım yok",
        "kalkmis" => "Önceki sorgudaki haczimiz yok",
        "hacizli_kayip" => "Hacizli varlık sorguda yok",
        "cevap_celiski" => "Banka “yok” demişti, sorguda hesap var",
        _ => "(uyarı yok)",
    }
}

// ── Karşılaştırma anahtarları ────────────────────────────────────────────────────────────────────

/// Plaka: yalnız harf ve rakam ("35 ABC 123" = "35ABC123").
pub fn plaka_anahtari(s: &str) -> String {
    tr_kucuk(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Zincirdeki taşınmaz konusundan ("İL / İLÇE / MAHALLE / ada/parsel"; sonda "(bağımsız bölüm …)" olabilir) parsel anahtarı.
pub fn parsel_konu_anahtari(konu: &str) -> Option<String> {
    let k = konu.split(" (bağımsız").next().unwrap_or("");
    let p: Vec<&str> = k.split(" / ").map(str::trim).filter(|x| !x.is_empty()).collect();
    if p.len() < 4 {
        return None;
    }
    let son = p[p.len() - 1];
    let (ada, parsel) = son.rsplit_once('/').unwrap_or(("", son));
    Some(tasinmaz_anahtari(p[0], p[1], &p[2..p.len() - 1].join(" "), ada, parsel))
}

/// Banka adının anahtarı. Sorgu "T.C. ZİRAAT BANKASI A.Ş.", "T. GARANTİ BANKASI A.Ş." yazar; tebligat muhatabı
/// "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ", "… GENEL MÜDÜRLÜĞÜ" (gerçek veri, 29.11.2026). Ortak anahtar:
/// tür ve ülke sözcükleri atılmış ad ("ziraat", "garanti", "ziraat katilim", "yapi ve kredi").
pub fn banka_anahtari(ad: &str) -> String {
    const AT: [&str; 17] =
        ["t", "tc", "tas", "tao", "as", "turkiye", "turk", "cumhuriyeti", "anonim", "sirketi", "ortakligi", "genel", "mudurlugu", "bankasi", "bank", "banka", "sb"];
    let k: Vec<String> = tr_kucuk(ad)
        .split_whitespace()
        .map(|s| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>())
        .filter(|s| !s.is_empty() && !AT.contains(&s.as_str()))
        .collect();
    match k.join(" ").as_str() {
        // Ad değişikliği: QNB Finansbank → QNB Bank.
        "qnb finansbank" | "finansbank" => "qnb".to_string(),
        a => a.to_string(),
    }
}

/// İşveren unvanının anahtarı: şirket türü ve "sanayi / ticaret" sözcükleri atılmış ad.
pub fn isveren_anahtari(ad: &str) -> String {
    const AT: [&str; 14] = ["anonim", "sirketi", "limited", "ltd", "sti", "as", "sanayi", "ticaret", "san", "tic", "ve", "a", "s", "t"];
    ad_anahtari(ad).split(' ').filter(|s| !s.is_empty() && !AT.contains(s)).collect::<Vec<_>>().join(" ")
}

/// Unvanlarda yaygın kısaltmalar (SGK kaydı kısaltır, tebligat / talep metni açık yazar; kullanıcı 14.12.2026).
const ISVEREN_KISALTMA: [(&str, &str); 44] = [
    ("tas", "tasimacilik"), ("ins", "insaat"), ("koop", "kooperatifi"), ("kooperatif", "kooperatifi"), ("paz", "pazarlama"), ("nak", "nakliyat"),
    ("ith", "ithalat"), ("ihr", "ihracat"), ("end", "endustri"), ("endus", "endustri"), ("mak", "makina"), ("muh", "muhendislik"),
    ("muhen", "muhendislik"), ("elek", "elektrik"), ("elk", "elektrik"), ("tur", "turizm"), ("teks", "tekstil"), ("tekst", "tekstil"),
    ("oto", "otomotiv"), ("hiz", "hizmetleri"), ("hizm", "hizmetleri"), ("yap", "yapi"), ("mad", "madencilik"), ("mob", "mobilya"),
    ("org", "organizasyon"), ("dag", "dagitim"), ("pet", "petrol"), ("akar", "akaryakit"), ("tar", "tarim"), ("hay", "hayvancilik"),
    ("urn", "urunleri"), ("uru", "urunleri"), ("mum", "mumessillik"), ("plas", "plastik"), ("kim", "kimya"), ("gay", "gayrimenkul"),
    ("bil", "bilgisayar"), ("yaz", "yazilim"), ("dan", "danismanlik"), ("guv", "guvenlik"), ("sag", "saglik"), ("egt", "egitim"),
    ("taah", "taahhut"), ("ort", "ortakligi"),
];

/// Karşılaştırma için sözcükler: kısaltmalar açılır; "sınırlı sorumlu" (S.S.) atılır.
fn isveren_sozcukleri(a: &str) -> Vec<&str> {
    a.split(' ')
        .filter(|s| !s.is_empty() && !["sinirli", "sorumlu", "ss"].contains(s))
        .map(|s| ISVEREN_KISALTMA.iter().find(|(k, _)| *k == s).map(|(_, u)| *u).unwrap_or(s))
        .collect()
}

/// İki işveren anahtarı aynı işvereni mi gösteriyor: eşit ya da biri ötekinin başı (en az iki sözcük ve 8 harf).
/// Kısaltmalar açılır ve sözcük arası boşluklar yok sayılır: SGK "ASRINAY TU RİZM TAŞ.İNŞ." ile tebligattaki "ASRINAY
/// TURİZM TAŞIMACILIK İNŞAAT …", "S.S.KALABA K … KOOP." ile "SINIRLI SORUMLU KALABAK … KOOPERATİFİ" aynı işverendir
/// (kullanıcı 14.12.2026: "bu genel bir sorun"). Baş eşleşmesi yine uzun adın bir sözcük sınırında bitmelidir.
pub fn isveren_es(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let (sa, sb) = (isveren_sozcukleri(a), isveren_sozcukleri(b));
    let (ka, kb) = (sa.concat(), sb.concat());
    if ka.is_empty() || kb.is_empty() {
        return false;
    }
    if ka == kb {
        return true;
    }
    let ((kisa, kisa_s), uzun_s) = if ka.len() <= kb.len() { ((ka, sa.len()), &sb) } else { ((kb, sb.len()), &sa) };
    if kisa.len() < 8 || kisa_s < 2 {
        return false;
    }
    // Uzun adın sözcük sınırlarında biriken baş: kısa ada eşit olan var mı (son sözcük hariç; eşitlik yukarıda).
    let mut bas = String::new();
    for s in uzun_s.iter().take(uzun_s.len().saturating_sub(1)) {
        bas.push_str(s);
        if bas == kisa {
            return true;
        }
        if bas.len() >= kisa.len() {
            break;
        }
    }
    false
}

// ── Varlık, karşılaştırma ───────────────────────────────────────────────────────────────────────

/// Bir sorgudaki varlık kaydı.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kayit {
    /// Kimlik: eski ve yeni sorgudaki aynı varlığı bulur.
    pub anahtar: String,
    /// Haciz adımlarıyla eşleşme anahtarları (türe göre; alacakta [daire anahtarı, dosya no]).
    pub es: Vec<String>,
    pub konu: String,
    pub ek: String,
    /// Sorguda haczimizin günü (araç, taşınmaz).
    pub haciz: Option<NaiveDate>,
    /// Sorguya göre haczimiz düşmüş.
    pub dustu: bool,
    pub sira: Option<i32>,
    /// Araçta haczimiz yakalama şerhiyle korunuyor (düşmez).
    pub korumali: bool,
    /// Önümüzdeki / öteki şerhlerin özeti ("2 kamu haczi, 1 rehin").
    pub onde: String,
    /// Maaş: kamu işveren (yazı KEP ile gider; tebligat kaydı beklenmez).
    pub kamu: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Degisim {
    /// Tek sorgu var: karşılaştıracak önceki sorgu yok.
    Ilk,
    /// Önceki sorguda yoktu.
    Yeni,
    Ayni,
    /// Önceki sorguda vardı, son sorguda yok.
    Kayboldu,
}

/// Karar verilecek varlık: son sorgudaki kayıt (kaybolan varlıkta önceki sorgudaki) ve önceki sorguyla farkı.
#[derive(Debug, Clone, PartialEq)]
pub struct Varlik {
    /// arac | tasinmaz | banka | maas | alacak | sgk | posta_ceki (`haciz_zincir.kalem` ile aynı kodlar)
    pub tur: &'static str,
    pub k: Kayit,
    pub sorgu_gunu: NaiveDate,
    pub onceki_gunu: Option<NaiveDate>,
    pub degisim: Degisim,
    /// Önceki sorguda geçerli (düşmemiş) haczimizin günü.
    pub onceki_haciz: Option<NaiveDate>,
}

/// Son sorgunun kayıtlarını önceki sorgununkilerle karşılaştırır. Saf işlev.
pub fn karsilastir(tur: &'static str, son: &[Kayit], son_gunu: NaiveDate, onceki: Option<(&[Kayit], NaiveDate)>) -> Vec<Varlik> {
    let eski: HashMap<&str, &Kayit> = onceki.map(|(k, _)| k.iter().map(|x| (x.anahtar.as_str(), x)).collect()).unwrap_or_default();
    let onceki_gunu = onceki.map(|(_, g)| g);
    let gecerli = |k: &Kayit| k.haciz.filter(|_| !k.dustu);
    let mut out: Vec<Varlik> = son
        .iter()
        .map(|k| {
            let (degisim, onceki_haciz) = match (onceki, eski.get(k.anahtar.as_str())) {
                (None, _) => (Degisim::Ilk, None),
                (Some(_), Some(e)) => (Degisim::Ayni, gecerli(e)),
                (Some(_), None) => (Degisim::Yeni, None),
            };
            Varlik { tur, k: k.clone(), sorgu_gunu: son_gunu, onceki_gunu, degisim, onceki_haciz }
        })
        .collect();
    if let Some((eskiler, _)) = onceki {
        let yeni: HashSet<&str> = son.iter().map(|k| k.anahtar.as_str()).collect();
        for e in eskiler.iter().filter(|e| !yeni.contains(e.anahtar.as_str())) {
            out.push(Varlik { tur, k: e.clone(), sorgu_gunu: son_gunu, onceki_gunu, degisim: Degisim::Kayboldu, onceki_haciz: gecerli(e) });
        }
    }
    out
}

// ── Karar ────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Karar {
    pub grup: &'static str,
    /// Eşleşen (ya da belirsizliğe yol açan) haciz adımı.
    pub zincir: Option<i64>,
    pub neden: String,
    pub haciz: Option<NaiveDate>,
    pub son_gun: Option<NaiveDate>,
    /// Haciz düşmez (yakalama şerhi).
    pub suresiz: bool,
    pub sira: Option<i32>,
    /// (kod, açıklama)
    pub uyari: Vec<(&'static str, String)>,
}

/// Zincirin konusu bu varlığı gösteriyor mu.
fn konu_eslesir(v: &Varlik, konu: &str) -> bool {
    match v.tur {
        "arac" => v.k.es.contains(&plaka_anahtari(konu)),
        "tasinmaz" => parsel_konu_anahtari(konu).is_some_and(|a| v.k.es.contains(&a)),
        "banka" => v.k.es.contains(&banka_anahtari(konu)),
        "maas" => v.k.es.iter().any(|e| isveren_es(e, &isveren_anahtari(konu))),
        "alacak" => v.k.es.len() == 2 && no_coz(konu).as_deref() == Some(v.k.es[1].as_str()) && ad_anahtari(konu).contains(v.k.es[0].as_str()),
        _ => false,
    }
}

fn muhatap_eslesir(v: &Varlik, ad: &str) -> bool {
    match v.tur {
        "banka" => v.k.es.contains(&banka_anahtari(ad)),
        "maas" => v.k.es.iter().any(|e| isveren_es(e, &isveren_anahtari(ad))),
        _ => false,
    }
}

/// Zincir bu varlığa ait mi (konusundan). SGK ve posta çekinde varlık tür düzeyindedir: türün her zinciri eşleşir.
/// Kamu işverende KEP ile giden maaş yazısı (muhatabı kayıtlı değildir) kamu işverenle eşleşir.
fn zincir_eslesir(v: &Varlik, z: &ZincirOzeti) -> bool {
    match v.tur {
        "sgk" | "posta_ceki" => true,
        "maas" if v.k.kamu && z.kep && z.konular.is_empty() => true,
        _ => z.konular.iter().any(|k| konu_eslesir(v, k)),
    }
}

/// Zincirin "Tümü" grubundan varlık grubu.
fn zincir_grubu(z: &ZincirOzeti) -> &'static str {
    match z.grup {
        "var" => "hacizli",
        "uzere" => "uzere",
        "dustu" | "kaldirildi" | "red" => "yeniden",
        _ => "surecte",
    }
}

fn zincir_nedeni(z: &ZincirOzeti) -> String {
    if z.ozet.is_empty() {
        z.grup_etiket.clone()
    } else {
        format!("{}: {}", z.grup_etiket, z.ozet)
    }
}

/// Türün cümle içindeki adı (küçük harfle).
fn kucuk_ad(tur: &str) -> &'static str {
    match tur {
        "arac" => "araç",
        "tasinmaz" => "taşınmaz",
        "banka" => "banka",
        "maas" => "maaş",
        "alacak" => "dosya alacağı",
        "sgk" => "SGK",
        "posta_ceki" => "posta çeki",
        _ => "",
    }
}

fn en_yeni<'a>(l: &[&'a ZincirOzeti]) -> Option<&'a ZincirOzeti> {
    l.iter().copied().max_by_key(|z| (z.ilk_gun, z.id))
}

fn tur_nesnesi(tur: &str) -> &'static str {
    match tur {
        "arac" => "hangi araç",
        "tasinmaz" => "hangi taşınmaz",
        "banka" => "hangi bankalar",
        "maas" => "hangi işveren",
        "alacak" => "hangi dosya",
        _ => "hangi varlık",
    }
}

/// Varlığın durumu: sorgunun haciz kaydı, önceki sorgu ve dosyanın haciz adımları (`zincirler`) birlikte. Saf işlev.
pub fn karar_ver(v: &Varlik, zincirler: &[ZincirOzeti], bugun: NaiveDate) -> Karar {
    let ayni_tur: Vec<&ZincirOzeti> = zincirler.iter().filter(|z| z.kalem == v.tur && z.grup != "yenilendi").collect();
    let es: Vec<&ZincirOzeti> = ayni_tur.iter().copied().filter(|z| zincir_eslesir(v, z)).collect();
    let mut k = Karar::default();
    let yeni_on_eki = if v.degisim == Degisim::Yeni { "Bu sorguda ilk kez çıktı. " } else { "" };

    // Hacizli: son güne göre grup (süresi dolduysa yeniden; yakalama şerhiyle korunan düşmez).
    let hacizli = |k: &mut Karar, haciz: Option<NaiveDate>, son_gun: Option<NaiveDate>, suresiz: bool, neden: String| {
        k.haciz = haciz;
        k.suresiz = suresiz;
        k.son_gun = if suresiz { None } else { son_gun };
        k.sira = v.k.sira;
        match k.son_gun.map(|s| (s - bugun).num_days()) {
            Some(n) if n < 0 => {
                k.grup = "yeniden";
                k.neden = format!("Haczimiz {} günü düştü", gy(k.son_gun.unwrap()));
                k.sira = None;
            }
            Some(n) if n <= UZERE_GUN => {
                k.grup = "uzere";
                k.neden = format!("{neden} · {n} gün kaldı");
            }
            _ => {
                k.grup = "hacizli";
                k.neden = neden;
            }
        }
    };

    // Önceki sorguda vardı, son sorguda yok.
    if v.degisim == Degisim::Kayboldu {
        k.grup = "yok";
        k.neden = format!("{} sorgusunda vardı; {} sorgusunda yok", v.onceki_gunu.map(gy).unwrap_or_default(), gy(v.sorgu_gunu));
        let z = en_yeni(&es);
        k.zincir = z.map(|z| z.id);
        if v.onceki_haciz.is_some() || z.is_some_and(|z| matches!(zincir_grubu(z), "hacizli" | "uzere")) {
            k.haciz = v.onceki_haciz.or(z.and_then(|z| z.haciz_gunu));
            k.uyari.push(("hacizli_kayip", "Hacizli görünen varlık son sorguda yok (satılmış ya da devredilmiş olabilir).".into()));
        }
        return k;
    }

    // Araç ve taşınmaz: sorgunun kendi haciz kaydı var.
    if matches!(v.tur, "arac" | "tasinmaz") {
        let gecerli = v.k.haciz.filter(|_| !v.k.dustu);
        let sorgudan = |k: &mut Karar, h: NaiveDate| {
            let neden = if v.k.korumali { "Sorguda haczimiz var; yakalama şerhi olduğundan düşmez".to_string() } else { "Sorguda haczimiz var".to_string() };
            hacizli(k, Some(h), haciz_son_gunu(h), v.k.korumali, neden);
        };
        if let Some(z) = en_yeni(&es) {
            k.zincir = Some(z.id);
            match (zincir_grubu(z), gecerli) {
                ("hacizli" | "uzere", None) if v.k.dustu => {
                    k.grup = "yeniden";
                    k.haciz = v.k.haciz;
                    k.neden = format!("Sorguya göre haczimiz düşmüş (haciz günü {})", v.k.haciz.map(gy).unwrap_or_default());
                }
                ("hacizli" | "uzere", _) => {
                    // Sorgu daha yeni bir geçerli haczimizi gösteriyorsa (yeniden konmuş) süre ondan.
                    let (haciz, son_gun) = match (z.haciz_gunu, gecerli) {
                        (zg, Some(sg)) if zg.map_or(true, |zg| sg > zg) => (Some(sg), haciz_son_gunu(sg)),
                        (zg, sg) => (zg.or(sg), z.son_gun.or_else(|| zg.or(sg).and_then(haciz_son_gunu))),
                    };
                    hacizli(&mut k, haciz, son_gun, v.k.korumali, zincir_nedeni(z));
                    if gecerli.is_none() && z.haciz_gunu.is_some_and(|g| g < v.sorgu_gunu) && k.grup != "yeniden" {
                        k.uyari.push((
                            "sorguda_yok",
                            format!("Evrakta haciz uygulanmış görünüyor ({}); {} sorgusunda haczimiz yok.", z.haciz_gunu.map(gy).unwrap_or_default(), gy(v.sorgu_gunu)),
                        ));
                    }
                }
                // Evrak eski kalmış olabilir: sorgu geçerli haczimizi gösteriyorsa sorgu esastır.
                (_, Some(h)) => sorgudan(&mut k, h),
                ("yeniden", None) => {
                    k.grup = "yeniden";
                    k.haciz = z.haciz_gunu;
                    k.neden = zincir_nedeni(z);
                }
                _ => {
                    k.grup = "surecte";
                    k.neden = zincir_nedeni(z);
                }
            }
            return k;
        }
        if let Some(h) = gecerli {
            sorgudan(&mut k, h);
            if ayni_tur.is_empty() && k.grup != "yeniden" {
                k.uyari.push(("evrak_yok", format!("Sorguda haczimiz var; dosyanın kayıtlı evrakında {} haczi adımı yok (evrak listesi eski olabilir).", kucuk_ad(v.tur))));
            }
            if v.degisim == Degisim::Ayni && v.onceki_haciz.is_none() && v.onceki_gunu.is_some() && k.grup != "yeniden" {
                k.neden = format!("{} (önceki sorguda yoktu: uygulanmış)", k.neden);
            }
            return k;
        }
        if v.k.dustu {
            k.grup = "yeniden";
            k.haciz = v.k.haciz;
            k.neden = match v.k.haciz {
                Some(h) => format!("Haczimiz düşmüş (haciz günü {})", gy(h)),
                None => "Haczimiz düşmüş".to_string(),
            };
            return k;
        }
        if let Some(o) = v.onceki_haciz {
            k.grup = "yeniden";
            k.neden = format!("Önceki sorguda haczimiz vardı ({}); bu sorguda yok", gy(o));
            k.uyari.push(("kalkmis", format!("{} sorgusundaki haczimiz {} sorgusunda görünmüyor (kaldırılmış olabilir).", v.onceki_gunu.map(gy).unwrap_or_default(), gy(v.sorgu_gunu))));
            return k;
        }
        // Sorguda haczimiz yok. Sorgudan SONRA başlamış, konusu bilinmeyen bir adım varsa bu varlığa ait olabilir.
        let sonraki: Vec<&ZincirOzeti> =
            ayni_tur.iter().copied().filter(|z| z.konular.is_empty() && z.ilk_gun >= Some(v.sorgu_gunu) && zincir_grubu(z) != "yeniden").collect();
        if let Some(z) = en_yeni(&sonraki) {
            k.grup = "belirsiz";
            k.zincir = Some(z.id);
            k.neden = format!("Sorgudan sonra {} haczi adımı var ({}); {} olduğu belge okununca kesinleşir", kucuk_ad(v.tur), z.grup_etiket, tur_nesnesi(v.tur));
        } else {
            k.grup = "konabilir";
            k.neden = format!("{yeni_on_eki}Sorguda haczimiz yok");
        }
        return k;
    }

    // Banka, maaş: muhatap başına tebligat kaydı (en yeni tebligat).
    let mut muhataplar: Vec<(&ZincirOzeti, &MuhatapOzeti)> =
        ayni_tur.iter().copied().flat_map(|z| z.muhataplar.iter().filter(|m| muhatap_eslesir(v, &m.ad)).map(move |m| (z, m))).collect();
    muhataplar.sort_by_key(|(z, m)| (m.gun.or(m.sonuc_gunu).or(z.ilk_gun), z.id));
    if let Some((z, m)) = muhataplar.last() {
        k.zincir = Some(z.id);
        let g = |x: Option<NaiveDate>| x.map(gy).unwrap_or_default();
        match m.sonuc.as_str() {
            "iade" => {
                k.grup = "yeniden";
                k.neden = format!("Tebligat iade döndü ({})", g(m.sonuc_gunu.or(m.gun))).replace(" ()", "");
            }
            "edildi" => {
                k.haciz = m.sonuc_gunu.or(m.gun);
                let teblig = format!("Tebliğ edildi {}", g(k.haciz)).trim_end().to_string();
                match (m.cevap_sonucu.as_str(), m.cevapli) {
                    ("var", _) => {
                        k.grup = "hacizli";
                        let tutar = m.cevap_tutari.filter(|t| *t > 0).map(|t| format!(" ({} TL)", crate::icra_sorgu_tur::para(t as f64 / 100.0))).unwrap_or_default();
                        k.neden = format!("{teblig}; cevap: hesap var{tutar}");
                    }
                    ("yok", _) if v.tur == "banka" && m.cevap_gunu.is_some_and(|c| c < v.sorgu_gunu) => {
                        k.grup = "yeniden";
                        k.neden = format!("Banka {} günlü cevabında hesap bildirmedi; {} sorgusunda hesap görünüyor", g(m.cevap_gunu), gy(v.sorgu_gunu));
                        k.uyari.push(("cevap_celiski", k.neden.clone()));
                    }
                    ("yok", _) => {
                        k.grup = "hacizli";
                        k.neden = format!("{teblig}; cevap: hesap yok");
                    }
                    (_, true) => {
                        k.grup = "hacizli";
                        k.neden = format!("{teblig}; cevap geldi {} (içeriği okunmadı)", g(m.cevap_gunu)).replace("  (", " (");
                    }
                    _ => {
                        k.grup = "surecte";
                        k.neden = format!("{teblig}; cevap bekleniyor");
                    }
                }
            }
            _ => {
                k.grup = "surecte";
                k.neden = format!("Tebligat çıktı {}; sonucu bekleniyor", g(m.gun)).replace("  ;", ";").replace(" ;", ";");
            }
        }
        return k;
    }
    // Konudan eşleşen adım (talepteki banka / işveren, alacak haczinin hedefi; SGK ve posta çekinde türün adımı).
    if let Some(z) = en_yeni(&es) {
        k.zincir = Some(z.id);
        k.grup = match zincir_grubu(z) {
            "uzere" => "hacizli",
            g => g,
        };
        k.haciz = if k.grup == "hacizli" { z.haciz_gunu.or(z.ilk_gun) } else { None };
        k.neden = zincir_nedeni(z);
        return k;
    }
    // Hangi bankaya / işverene / dosyaya ait olduğu bilinmeyen adım varsa "konabilir" denmez.
    let bilinmeyen: Vec<&ZincirOzeti> =
        ayni_tur.iter().copied().filter(|z| z.konular.is_empty() && z.muhataplar.is_empty() && zincir_grubu(z) != "yeniden").collect();
    if let Some(z) = en_yeni(&bilinmeyen) {
        k.grup = "belirsiz";
        k.zincir = Some(z.id);
        k.neden = format!(
            "Dosyada {} {} haczi adımı var; {} olduğu bilinmiyor (belge okununca kesinleşir)",
            bilinmeyen.len(),
            kucuk_ad(v.tur),
            tur_nesnesi(v.tur)
        );
        return k;
    }
    k.grup = "konabilir";
    k.neden = format!(
        "{yeni_on_eki}{}",
        match v.tur {
            "banka" => "Bu bankaya haciz ihbarnamesi gitmemiş",
            "maas" => "Bu işverene maaş haczi yazısı gitmemiş",
            "alacak" => "Bu dosyadaki alacağına haciz konmamış",
            _ => "Haciz adımı yok",
        }
    );
    k
}

// ── Satır ────────────────────────────────────────────────────────────────────────────────

/// Varlığın ve kararının liste satırı ([`SUTUNLAR`] sırasıyla).
pub fn satir_kur(dosya: i64, d: &DosyaBilgi, borclu: &str, v: &Varlik, k: &Karar, bugun: NaiveDate) -> Satir {
    let sira = match k.sira {
        Some(n) => Hucre { metin: format!("{n}."), sayi: Some(i64::from(n)), ..Hucre::default() },
        None => Hucre::default(),
    }
    .ek(if v.k.onde.is_empty() { String::new() } else { format!("Öteki şerhler: {}", v.k.onde) });
    let son_gun = if k.suresiz {
        Hucre::metin("süresiz").ek("Yakalama şerhi var: haciz düşmez.")
    } else {
        let h = Hucre::tarih(k.son_gun);
        match k.son_gun.map(|s| (s - bugun).num_days()) {
            Some(n) if n < 0 => h.ton("kritik").ek(format!("{} gün önce düştü.", -n)),
            Some(n) if n <= UZERE_GUN => h.ton("uyari").ek(format!("{n} gün kaldı.")),
            Some(n) => h.ek(format!("{n} gün kaldı.")),
            None => h,
        }
    };
    let uyari = if k.uyari.is_empty() {
        Hucre { deger: vec![String::new()], ..Hucre::default() }
    } else {
        Hucre {
            metin: uyari_etiketi(k.uyari[0].0).to_string() + &if k.uyari.len() > 1 { format!(" +{}", k.uyari.len() - 1) } else { String::new() },
            deger: k.uyari.iter().map(|u| u.0.to_string()).collect(),
            ek: k.uyari.iter().map(|u| u.1.clone()).collect::<Vec<_>>().join("\n"),
            ton: "uyari",
            ..Hucre::default()
        }
    };
    let gecerli = v.k.haciz.filter(|_| !v.k.dustu);
    let degisim_kodu = match v.degisim {
        Degisim::Ilk => "ilk",
        Degisim::Yeni => "yeni",
        Degisim::Kayboldu => "kayboldu",
        Degisim::Ayni if v.onceki_haciz.is_some() && gecerli.is_none() => "haciz_gitti",
        Degisim::Ayni if v.onceki_haciz.is_none() && gecerli.is_some() => "haciz_geldi",
        Degisim::Ayni => "ayni",
    };
    let degisim = Hucre::kodlu(degisim_etiketi(degisim_kodu), degisim_kodu)
        .ton(match degisim_kodu {
            "yeni" | "haciz_geldi" => "iyi",
            "kayboldu" | "haciz_gitti" => "kritik",
            _ => "",
        })
        .ek(match v.onceki_gunu {
            Some(g) => format!("Önceki sorgu: {}. Son sorgu: {}.", gy(g), gy(v.sorgu_gunu)),
            None => "Bu borçlu için bu türde tek sorgu var; karşılaştırma ikinci sorgudan sonra yapılır.".to_string(),
        });
    let neden = Hucre::metin(k.neden.clone()).ton(match k.grup {
        "yeniden" => "kritik",
        "uzere" => "uyari",
        "hacizli" => "iyi",
        "surecte" => "bekle",
        _ => "",
    });
    Satir {
        zincir: k.zincir.unwrap_or(0),
        dosya,
        birim: d.birim.clone(),
        dosya_no: d.dosya_no.clone(),
        yil: d.yil,
        sira_no: d.sira_no,
        acilis: d.acilis,
        alacaklilar: d.alacaklilar.clone(),
        borclular: vec![borclu.to_string()],
        kume: kume_bul(&d.birim),
        istek: d.istek,
        tur: v.tur.to_string(),
        tg: tur_grubu(v.tur),
        grup: k.grup,
        alan: vec![
            Hucre::kodlu(tur_adi(v.tur), v.tur),
            Hucre::metin(v.k.konu.clone()).ek(v.k.ek.clone()),
            neden,
            sira,
            Hucre::tarih(k.haciz),
            son_gun,
            uyari,
            degisim,
            Hucre::tarih(Some(v.sorgu_gunu)).ek("Bu varlığın görüldüğü son sorgunun günü."),
        ],
        ilk_gun: Some(v.sorgu_gunu),
        anahtar: String::new(),
        bag: None,
        avukatlar: Vec::new(),
        avukat_ad: String::new(),
    }
}

// ── Veritabanı ─────────────────────────────────────────────────────────────────────────────

/// Sorgu türü → varlık türü (haciz kalemi).
const SORGU_TURLERI: [(&str, &str); 7] =
    [("arac", "arac"), ("tapu", "tasinmaz"), ("banka", "banka"), ("sgk", "maas"), ("icra_dosyasi", "alacak"), ("sgk_haciz", "sgk"), ("posta_ceki", "posta_ceki")];

fn birlestir(parcalar: &[String]) -> String {
    parcalar.iter().filter(|x| !x.trim().is_empty()).map(|x| x.trim().to_string()).collect::<Vec<_>>().join(", ")
}

/// Verilen sorguların varlık kayıtları: sorgu kimliği → kayıtlar. `turler`: sorgu kimliği → sorgu türü.
fn kayitlari_oku<C: GenericClient>(c: &mut C, turler: &HashMap<i64, String>) -> Result<HashMap<i64, Vec<Kayit>>, String> {
    let mut out: HashMap<i64, Vec<Kayit>> = HashMap::new();
    let idler = |tur: &str| -> Vec<i64> { turler.iter().filter(|(_, t)| t.as_str() == tur).map(|(i, _)| *i).collect() };
    let adet = |n: i32, ad: &str| if n > 0 { format!("{n} {ad}") } else { String::new() };

    let ar = idler("arac");
    if !ar.is_empty() {
        for r in c
            .query(
                "SELECT a.sorgu_id, a.plaka, a.plaka_maskeli, a.marka, a.ticari_ad, a.model_yili,
                        COALESCE((SELECT max(m.ekleme_zamani)::date FROM sorgu_arac_mahrumiyet m WHERE m.arac_id = a.id AND m.bizim AND m.gecerli),
                                 a.bizim_haciz_tarihi::date),
                        a.bizim_haciz_dustu, a.haciz_sirasi,
                        a.kamu_haciz_sayisi, a.rehin_sayisi, a.yakalama_var, a.gecerli_icra_haciz_sayisi,
                        EXISTS (SELECT 1 FROM sorgu_arac_mahrumiyet m WHERE m.arac_id = a.id AND m.bizim AND m.yakalama_korumali)
                   FROM sorgu_arac a WHERE a.sorgu_id = ANY($1) ORDER BY a.sorgu_id, a.sira, a.id",
                &[&ar],
            )
            .map_err(hata)?
        {
            let (plaka, maskeli): (String, String) = (r.get(1), r.get(2));
            let acik = !plaka.trim().is_empty();
            let anahtar = plaka_anahtari(if acik { &plaka } else { &maskeli });
            let yakalama: bool = r.get(11);
            out.entry(r.get(0)).or_default().push(Kayit {
                es: if acik { vec![anahtar.clone()] } else { Vec::new() },
                anahtar,
                konu: if acik { plaka.trim().to_string() } else { maskeli.trim().to_string() },
                ek: [r.get::<_, String>(3), r.get::<_, String>(4), r.get::<_, String>(5)].iter().filter(|x| !x.trim().is_empty()).map(|x| x.trim().to_string()).collect::<Vec<_>>().join(" "),
                haciz: r.get(6),
                dustu: r.get(7),
                sira: r.get(8),
                korumali: r.get(13),
                onde: birlestir(&[
                    adet(r.get(9), "kamu haczi"),
                    adet(r.get(10), "rehin"),
                    adet(r.get(12), "geçerli icra haczi"),
                    if yakalama { "yakalama şerhi".to_string() } else { String::new() },
                ]),
                kamu: false,
            });
        }
    }

    let tp = idler("tapu");
    if !tp.is_empty() {
        for r in c
            .query(
                "SELECT t.sorgu_id, t.il, t.ilce, t.mahalle, t.ada, t.parsel, t.nitelik, COALESCE(t.alt_tasinmaz_id, 0), COALESCE(h.pay, ''), COALESCE(h.payda, ''),
                        COALESCE((SELECT max(k.islenme_tarihi)::date FROM sorgu_tasinmaz_takyidat k WHERE k.hisse_kayit_id = h.id AND k.bizim AND k.gecerli),
                                 h.bizim_haciz_tarihi::date),
                        COALESCE(h.bizim_haciz_dustu, false), h.haciz_sirasi, COALESCE(h.kamu_haciz_sayisi, 0),
                        COALESCE(h.ipotek_sayisi, 0), COALESCE(h.gecerli_icra_haciz_sayisi, 0)
                   FROM sorgu_tasinmaz t LEFT JOIN sorgu_tasinmaz_hisse h ON h.tasinmaz_kayit_id = t.id
                  WHERE t.sorgu_id = ANY($1) ORDER BY t.sorgu_id, t.sira, t.id, h.sira, h.id",
                &[&tp],
            )
            .map_err(hata)?
        {
            let (il, ilce, mahalle, ada, parsel): (String, String, String, String, String) = (r.get(1), r.get(2), r.get(3), r.get(4), r.get(5));
            let (pay, payda): (String, String) = (r.get(8), r.get(9));
            let pa = tasinmaz_anahtari(&il, &ilce, &mahalle, &ada, &parsel);
            let ada_parsel = if ada.trim().is_empty() { parsel.trim().to_string() } else { format!("{}/{}", ada.trim(), parsel.trim()) };
            let hisse = if pay.trim().is_empty() { String::new() } else { format!("pay {}", crate::icra_sorgu_tur::pay_yaz(&pay, &payda)) };
            out.entry(r.get(0)).or_default().push(Kayit {
                anahtar: format!("{pa}#{}#{}/{}", r.get::<_, i64>(7), pay.trim(), payda.trim()),
                es: vec![pa],
                konu: [il.trim(), ilce.trim(), mahalle.trim(), ada_parsel.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" / "),
                ek: birlestir(&[r.get::<_, String>(6), hisse]),
                haciz: r.get(10),
                dustu: r.get(11),
                sira: r.get(12),
                korumali: false,
                onde: birlestir(&[adet(r.get(13), "kamu haczi"), adet(r.get(14), "ipotek"), adet(r.get(15), "geçerli icra haczi")]),
                kamu: false,
            });
        }
    }

    let bn = idler("banka");
    if !bn.is_empty() {
        for r in c.query("SELECT sorgu_id, banka_adi FROM sorgu_banka WHERE sorgu_id = ANY($1) ORDER BY sorgu_id, sira, id", &[&bn]).map_err(hata)? {
            let ad: String = r.get(1);
            let anahtar = banka_anahtari(&ad);
            let liste = out.entry(r.get(0)).or_default();
            if !anahtar.is_empty() && !liste.iter().any(|k| k.anahtar == anahtar) {
                liste.push(Kayit { es: vec![anahtar.clone()], anahtar, konu: ad.trim().to_string(), ..Kayit::default() });
            }
        }
    }

    // Maaş: yalnız hâlen çalıştığı işyerleri (kullanıcı kararı 29.11.2026); işten çıkışı kayıtlı olan listelenmez.
    let sg = idler("sgk");
    if !sg.is_empty() {
        for r in c
            .query(
                "SELECT a.sorgu_id, a.alt_tur, COALESCE(NULLIF(c.isyeri_unvan, ''), c.kurum), COALESCE(c.son_ise_giris, c.ilk_ise_giris),
                        c.donem, COALESCE(NULLIF(c.vergi_no, ''), i.vergi_no, ''), COALESCE(NULLIF(c.isyeri_sicil_no, ''), i.sicil_no, ''),
                        COALESCE(NULLIF(c.isyeri_adresi, ''), i.adres, ''), c.araci_turu, c.asil_isveren_unvan
                   FROM sorgu_sgk_calisma c JOIN sorgu_sgk_alt a ON a.id = c.alt_id LEFT JOIN isveren i ON i.id = c.isveren_id
                  WHERE a.sorgu_id = ANY($1) AND c.isten_cikis IS NULL AND a.alt_tur IN ('ssk_calisan', 'kamu_calisan') ORDER BY a.sorgu_id, a.id, c.id",
                &[&sg],
            )
            .map_err(hata)?
        {
            let unvan: String = r.get::<_, Option<String>>(2).unwrap_or_default();
            let kamu = r.get::<_, String>(1) == "kamu_calisan";
            let anahtar = isveren_anahtari(&unvan);
            let giris: Option<NaiveDate> = r.get(3);
            let liste = out.entry(r.get(0)).or_default();
            if !anahtar.is_empty() && !liste.iter().any(|k| k.anahtar == anahtar) {
                liste.push(Kayit {
                    es: vec![anahtar.clone()],
                    anahtar,
                    konu: unvan.trim().to_string(),
                    // Satırda işverenin kimliği ve adresi (30.11.2026): talep ve tebligat için gereken bilgi listede görünsün.
                    ek: birlestir(&[
                        giris.map(|g| format!("işe giriş {}", gy(g))).unwrap_or_default(),
                        { let d: String = r.get(4); if d.is_empty() { String::new() } else { format!("son prim dönemi {d}") } },
                        { let v: String = r.get(5); if v.is_empty() { String::new() } else { format!("VKN {v}") } },
                        { let v: String = r.get(6); if v.is_empty() { String::new() } else { format!("sicil {v}") } },
                        { let v: String = r.get(8); let a: String = r.get(9); if v == "Alt İşveren" && !a.is_empty() { format!("alt işveren; asıl işveren {a}") } else { String::new() } },
                        { let v: String = r.get(7); if v.trim().is_empty() { String::new() } else { format!("adres: {}", v.split_whitespace().collect::<Vec<_>>().join(" ")) } },
                        if kamu { "kamu işveren: yazı KEP ile gider".to_string() } else { String::new() },
                    ]),
                    kamu,
                    ..Kayit::default()
                });
            }
        }
    }

    let ic = idler("icra_dosyasi");
    if !ic.is_empty() {
        for r in c
            .query("SELECT sorgu_id, birim_adi, dosya_no, durum, taraf_rolu FROM sorgu_icra_dosyasi WHERE sorgu_id = ANY($1) ORDER BY sorgu_id, sira, id", &[&ic])
            .map_err(hata)?
        {
            let (birim, no, durum, rol): (String, String, String, String) = (r.get(1), r.get(2), r.get(3), r.get(4));
            if !tr_kucuk(&rol).contains("alacakl") {
                continue;
            }
            let Some(n) = no_coz(&no) else { continue };
            let b = ad_anahtari(&birim);
            out.entry(r.get(0)).or_default().push(Kayit {
                anahtar: format!("{b}|{n}"),
                es: vec![b, n],
                konu: format!("{} - {}", birim.trim(), no.trim()),
                ek: durum.trim().to_string(),
                ..Kayit::default()
            });
        }
    }

    let sh = idler("sgk_haciz");
    if !sh.is_empty() {
        for r in c.query("SELECT sorgu_id, count(*) FROM sorgu_sgk_haciz WHERE sorgu_id = ANY($1) GROUP BY sorgu_id", &[&sh]).map_err(hata)? {
            let n: i64 = r.get(1);
            out.entry(r.get(0)).or_default().push(Kayit { anahtar: "sgk".into(), konu: "SGK hak ve alacakları".into(), ek: format!("{n} kayıt"), ..Kayit::default() });
        }
    }

    let pc = idler("posta_ceki");
    if !pc.is_empty() {
        for r in c
            .query(
                "SELECT sorgu_id, count(*), sum(hesap_bakiye)::float8, count(*) FILTER (WHERE haciz_koyan <> '') FROM sorgu_posta_ceki WHERE sorgu_id = ANY($1) GROUP BY sorgu_id",
                &[&pc],
            )
            .map_err(hata)?
        {
            let (n, bakiye, hacizli): (i64, Option<f64>, i64) = (r.get(1), r.get(2), r.get(3));
            out.entry(r.get(0)).or_default().push(Kayit {
                anahtar: "posta_ceki".into(),
                konu: "Posta çeki hesabı".into(),
                ek: birlestir(&[
                    if n > 1 { format!("{n} hesap") } else { String::new() },
                    bakiye.map(|b| format!("bakiye {} TL", crate::icra_sorgu_tur::para(b))).unwrap_or_default(),
                ]),
                onde: if hacizli > 0 { format!("{hacizli} hesapta başka haciz") } else { String::new() },
                ..Kayit::default()
            });
        }
    }
    Ok(out)
}

/// Verilen dosyaların varlık satırları. `zincirler`: dosya → haciz adımlarının özeti.
pub fn satirlari_oku<C: GenericClient>(
    c: &mut C,
    dosyalar: &HashMap<i64, DosyaBilgi>,
    zincirler: &HashMap<i64, Vec<ZincirOzeti>>,
    bugun: NaiveDate,
) -> Result<Vec<Satir>, String> {
    let mut idler: Vec<i64> = dosyalar.keys().copied().collect();
    idler.sort_unstable();
    let sorgu_turleri: Vec<&str> = SORGU_TURLERI.iter().map(|t| t.0).collect();
    // Borçlu + tür başına son iki başarılı sorgu (durum var / yok; hata ve engel kayıtları karşılaştırmaya girmez).
    struct Sorgu {
        id: i64,
        var: bool,
        gun: NaiveDate,
    }
    /// Sorgunun kayıtları ("yok" dönen sorguda boş).
    fn al<'a>(x: &Sorgu, kayitlar: &'a HashMap<i64, Vec<Kayit>>) -> &'a [Kayit] {
        if x.var {
            kayitlar.get(&x.id).map(Vec::as_slice).unwrap_or(&[])
        } else {
            &[]
        }
    }
    let mut sorgular: HashMap<(i64, i64, String), Vec<Sorgu>> = HashMap::new();
    let mut turler: HashMap<i64, String> = HashMap::new();
    for r in c
        .query(
            "SELECT id, dosya_id, borclu_id, sorgu_turu, durum, sorgulama_zamani::date FROM (
                SELECT s.id, s.dosya_id, s.borclu_id, s.sorgu_turu, s.durum, s.sorgulama_zamani,
                       row_number() OVER (PARTITION BY s.borclu_id, s.sorgu_turu ORDER BY s.sorgulama_zamani DESC, s.id DESC) AS sn
                  FROM borclu_sorgu s
                 WHERE s.dosya_id = ANY($1) AND s.sorgulama_zamani IS NOT NULL AND s.durum IN ('var', 'yok') AND s.sorgu_turu = ANY($2)) q
              WHERE sn <= 2 ORDER BY dosya_id, borclu_id, sorgu_turu, sn",
            &[&idler, &sorgu_turleri],
        )
        .map_err(hata)?
    {
        let (id, tur, durum): (i64, String, String) = (r.get(0), r.get(3), r.get(4));
        let var = durum == "var";
        if var {
            turler.insert(id, tur.clone());
        }
        sorgular.entry((r.get(1), r.get(2), tur)).or_default().push(Sorgu { id, var, gun: r.get(5) });
    }
    if sorgular.is_empty() {
        return Ok(Vec::new());
    }
    let kayitlar = kayitlari_oku(c, &turler)?;
    let baglar: Vec<i64> = sorgular.keys().map(|k| k.1).collect::<HashSet<_>>().into_iter().collect();
    let ad = crate::icra_api::ad_sql("t");
    let adlar: HashMap<i64, String> = c
        .query(&format!("SELECT x.id, {ad} FROM dosya_taraf x JOIN taraf t ON t.id = x.taraf_id WHERE x.id = ANY($1)"), &[&baglar])
        .map_err(hata)?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let bos_zincir: Vec<ZincirOzeti> = Vec::new();
    let mut anahtarlar: Vec<&(i64, i64, String)> = sorgular.keys().collect();
    anahtarlar.sort();
    let mut out = Vec::new();
    for a in anahtarlar {
        let (dosya, bag, sorgu_turu) = a;
        let (Some(d), Some(tur)) = (dosyalar.get(dosya), SORGU_TURLERI.iter().find(|t| t.0 == sorgu_turu).map(|t| t.1)) else { continue };
        let s = &sorgular[a];
        let onceki = s.get(1).map(|o| (al(o, &kayitlar), o.gun));
        let borclu = adlar.get(bag).map(String::as_str).unwrap_or("");
        for v in karsilastir(tur, al(&s[0], &kayitlar), s[0].gun, onceki) {
            let k = karar_ver(&v, zincirler.get(dosya).unwrap_or(&bos_zincir), bugun);
            out.push(satir_kur(*dosya, d, borclu, &v, &k, bugun));
        }
    }
    Ok(out)
}

// ── Testler ──────────────────────────────────────────────────────────────────────────

/// Gerçek veritabanı üzerinde senaryo; `veritabani::tests::uctan_uca` içinden, `icra_haciz_liste` senaryosundan SONRA
/// çağrılır (onun dosyalarını ve zincirlerini kullanır).
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use serde_json::{json, Value};
    let bugun = chrono::Local::now().date_naive();
    let gun = |n: i64| bugun - chrono::Duration::days(n);
    let d1: i64 = c
        .query_one("SELECT d.id FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE b.ad = 'Haciz Listesi Denemesi İcra Dairesi' AND d.dosya_no = '2026/901'", &[])
        .unwrap()
        .get(0);
    let b1: i64 = c.query_one("SELECT id FROM dosya_taraf WHERE dosya_id = $1 AND rol = 'borclu'", &[&d1]).unwrap().get(0);
    let sorgu = |c: &mut postgres::Client, tur: &str, gun_once: i64, durum: &str| -> i64 {
        c.query_one(
            "INSERT INTO borclu_sorgu (dosya_id, borclu_id, sorgu_turu, sorgulama_zamani, durum) VALUES ($1, $2, $3, now() - make_interval(days => $4), $5) RETURNING id",
            &[&d1, &b1, &tur, &(gun_once as i32), &durum],
        )
        .unwrap()
        .get(0)
    };
    // Araç: önceki sorgu (40 gün önce) iki araç; son sorgu (3 gün önce) üç araç.
    //   35 ABC 123: evrakta uygulanmış (30 gün önce), sorguda da haczimiz var → hacizli.
    //   06 XYZ 789: önceki sorguda haczimiz vardı, son sorguda yok → yeniden + uyarı (kalkmış).
    //   34 YENİ 01: yeni çıktı, haczimiz yok; dosyada sorgudan ÖNCE başlamış konusu bilinmeyen araç talebi var → konabilir.
    let eski = sorgu(c, "arac", 40, "var");
    let yeni = sorgu(c, "arac", 3, "var");
    let arac = |c: &mut postgres::Client, s: i64, plaka: &str, haciz: Option<i64>| {
        c.execute(
            "INSERT INTO sorgu_arac (sorgu_id, plaka, marka, bizim_haciz_tarihi, haciz_sirasi) VALUES ($1, $2, 'MARKA', now() - make_interval(days => $3), $4)",
            &[&s, &plaka, &haciz.map(|x| x as i32), &haciz.map(|_| 2i32)],
        )
        .unwrap();
    };
    arac(c, eski, "35 ABC 123", None);
    arac(c, eski, "06 XYZ 789", Some(200));
    arac(c, yeni, "35ABC123", Some(30));
    arac(c, yeni, "06 XYZ 789", None);
    arac(c, yeni, "34 YENİ 01", None);
    // Banka: tek sorgu. A BANKASI: tebliğ edildi, cevap "var" → hacizli. B BANKASI: tebliğ edildi, cevap yok → süreçte.
    // D BANKASI: hiç tebligat yok → konabilir.
    let banka = sorgu(c, "banka", 1, "var");
    for (i, ad) in ["A BANKASI A.Ş.", "T. B BANKASI A.Ş.", "D BANKASI A.Ş."].iter().enumerate() {
        c.execute("INSERT INTO sorgu_banka (sorgu_id, sira, banka_adi) VALUES ($1, $2, $3)", &[&banka, &(i as i32), ad]).unwrap();
    }
    // Taşınmaz: evrakta düşmek üzere (335 gün önce), sorguda da haczimiz var.
    let tapu = sorgu(c, "tapu", 2, "var");
    let t: i64 = c
        .query_one(
            "INSERT INTO sorgu_tasinmaz (sorgu_id, il, ilce, mahalle, ada, parsel, nitelik) VALUES ($1, 'İZMİR', 'BORNOVA', 'ERZENE MAH.', '1234', '5', 'ARSA') RETURNING id",
            &[&tapu],
        )
        .unwrap()
        .get(0);
    c.execute(
        "INSERT INTO sorgu_tasinmaz_hisse (tasinmaz_kayit_id, pay, payda, bizim_haciz_tarihi, haciz_sirasi) VALUES ($1, '1', '2', now() - interval '335 days', 1)",
        &[&t],
    )
    .unwrap();
    // Maaş: çıkışsız bir işveren; dosyadaki maaş adımının muhatabı başka (ESKİ İŞVEREN LTD) → konabilir.
    let sgk = sorgu(c, "sgk", 1, "var");
    let alt: i64 = c.query_one("INSERT INTO sorgu_sgk_alt (sorgu_id, alt_tur, durum) VALUES ($1, 'ssk_calisan', 'var') RETURNING id", &[&sgk]).unwrap().get(0);
    c.execute("INSERT INTO sorgu_sgk_calisma (alt_id, kapsam, isyeri_unvan) VALUES ($1, '4A', 'YENİ İŞVEREN SANAYİ VE TİCARET A.Ş.')", &[&alt]).unwrap();
    c.execute("INSERT INTO sorgu_sgk_calisma (alt_id, kapsam, isyeri_unvan, isten_cikis) VALUES ($1, '4A', 'ÇIKILMIŞ İŞVEREN LTD', current_date - 10)", &[&alt]).unwrap();

    let q = |ek: &[(&str, &str)]| -> HashMap<String, String> {
        [("birim", "Haciz Listesi Denemesi"), ("gorunum", "varlik")].iter().chain(ek.iter()).map(|(a, b)| (a.to_string(), b.to_string())).collect()
    };
    let l = crate::icra_haciz_liste::haciz_listesi(c, &q(&[]), bugun).unwrap();
    let satir = |l: &Value, konu: &str| -> Value { l["satirlar"].as_array().unwrap().iter().find(|s| s["alan"][1]["m"] == konu).cloned().unwrap_or(Value::Null) };
    let ozet = |s: &Value| (s["grup"].as_str().unwrap_or("").to_string(), s["alan"][7]["m"].as_str().unwrap_or("").to_string(), s["alan"][6]["m"].as_str().unwrap_or("").to_string());
    assert_eq!((&l["gorunum"], &l["toplam"], &l["dosya_sayisi"]), (&json!("varlik"), &json!(8), &json!(1)), "{l}");
    assert_eq!(ozet(&satir(&l, "35ABC123")), ("hacizli".into(), "Haczimiz göründü".into(), String::new()), "{l}");
    let kalkan = satir(&l, "06 XYZ 789");
    assert_eq!(ozet(&kalkan), ("yeniden".into(), "Haczimiz kayboldu".into(), "Önceki sorgudaki haczimiz yok".into()), "{kalkan}");
    assert_eq!(ozet(&satir(&l, "34 YENİ 01")), ("konabilir".into(), "Yeni çıktı".into(), String::new()), "{l}");
    assert!(satir(&l, "34 YENİ 01")["alan"][2]["m"].as_str().unwrap().starts_with("Bu sorguda ilk kez çıktı"), "{l}");
    let a = satir(&l, "A BANKASI A.Ş.");
    assert_eq!((a["grup"].as_str(), a["alan"][2]["m"].as_str().unwrap().contains("hesap var (1.250,50 TL)"), a["z"].as_i64().unwrap() > 0), (Some("hacizli"), true, true), "{a}");
    assert_eq!(satir(&l, "T. B BANKASI A.Ş.")["grup"], json!("surecte"), "{l}");
    assert_eq!(ozet(&satir(&l, "D BANKASI A.Ş.")), ("konabilir".into(), "İlk sorgu".into(), String::new()), "{l}");
    let tasinmaz = satir(&l, "İZMİR / BORNOVA / ERZENE MAH. / 1234/5");
    assert_eq!((tasinmaz["grup"].as_str(), tasinmaz["alan"][3]["m"].as_str(), tasinmaz["alan"][1]["ek"].as_str()), (Some("uzere"), Some("1."), Some("ARSA, pay 1/2")), "{tasinmaz}");
    assert_eq!(tasinmaz["alan"][5]["m"], json!(gy(haciz_son_gunu(gun(335)).unwrap())), "{tasinmaz}");
    let maas = satir(&l, "YENİ İŞVEREN SANAYİ VE TİCARET A.Ş.");
    assert_eq!((maas["grup"].as_str(), maas["borclular"].clone()), (Some("konabilir"), json!(["LİSTE BORÇLUSU BİR"])), "{maas}");
    assert!(satir(&l, "ÇIKILMIŞ İŞVEREN LTD").is_null(), "işten çıkışı kayıtlı işveren listelenmez");
    // Açılış süzgeci (haciz konabilir + yeniden haciz) ve görünüm çubuğundaki sayı.
    let acilis = crate::icra_haciz_liste::haciz_listesi(c, &q(&[("grup", "konabilir\nyeniden")]), bugun).unwrap();
    assert_eq!(acilis["toplam"], json!(4), "{acilis}");
    let varlik_adedi = l["gorunumler"].as_array().unwrap().iter().find(|g| g["kod"] == "varlik").unwrap()["adet"].as_i64().unwrap();
    assert!(varlik_adedi >= 4, "{}", l["gorunumler"]);
    assert_eq!(crate::icra_haciz_liste::dosya_kimlikleri(c, &q(&[("uyari", "kalkmis")]), bugun).unwrap(), vec![d1]);
    // Aynı araca 400 gün önce konmuş eski haciz (yeniden konmuş): "Tümü"de "Yenilendi", düşmüş değil; kartta aracın
    // geçmişinde. Varlık görünümünde araç yine hacizli (eski zincir durumunu belirlemez).
    let eski_z: i64 = c
        .query_one(
            "INSERT INTO haciz_zincir (dosya_id, anahtar, kaynak, kalem, durum, ilk_gun, yazi_tarihi, yazi_sayisi, ayrinti)
             VALUES ($1, 'eski-arac-hacz', 'talepsiz', 'arac', 'tamam', $2::date, $2::date, 1, $3) RETURNING id",
            &[&d1, &gun(400), &json!({"konular": ["35 ABC 123"], "islem_sonucu": "uygulandi", "haciz_gunu": gun(400).to_string()})],
        )
        .unwrap()
        .get(0);
    let tumu = crate::icra_haciz_liste::haciz_listesi(c, &[("birim".to_string(), "Haciz Listesi Denemesi".to_string()), ("tur".to_string(), "arac".to_string())].into_iter().collect(), bugun).unwrap();
    let eski_satir = tumu["satirlar"].as_array().unwrap().iter().find(|s| s["z"] == eski_z).cloned().unwrap();
    assert_eq!((eski_satir["grup"].as_str(), eski_satir["alan"][5]["ton"].as_str()), (Some("yenilendi"), Some("")), "{eski_satir}");
    assert!(eski_satir["alan"][5]["ek"].as_str().unwrap().contains("yeniden haciz konuldu"), "{eski_satir}");
    assert_eq!(ozet(&satir(&crate::icra_haciz_liste::haciz_listesi(c, &q(&[]), bugun).unwrap(), "35ABC123")).0, "hacizli");
    let kart = crate::icra_haciz_liste::dosya_ayrintisi(c, d1, bugun).unwrap();
    let kartlar = kart["varliklar"].as_array().unwrap();
    assert_eq!(kartlar.len(), 4, "üç araç ve bir taşınmaz: {kart}");
    let k35 = kartlar.iter().find(|k| k["konu"] == "35ABC123").unwrap();
    assert_eq!((k35["durum"]["grup"].as_str(), k35["bilgi"]["plaka"].as_str()), (Some("var"), Some("35ABC123")), "{k35}");
    let gecmis = k35["gecmis"].as_array().unwrap();
    assert_eq!(gecmis.last().map(|g| (g["durum"].as_str(), g["ton"].as_str(), g["zincir"].as_i64())), Some((Some("Yenilendi"), Some("notr"), Some(eski_z))), "{k35}");
    let kz = kart["zincirler"].as_array().unwrap().iter().find(|z| z["z"] == eski_z).cloned().unwrap();
    assert_eq!((kz["grup"].as_str(), kz["varliklar"].as_array().map(Vec::len)), (Some("yenilendi"), Some(1)), "{kz}");
    let tasinmaz_karti = kartlar.iter().find(|k| k["tur"] == "tasinmaz").unwrap();
    assert_eq!((tasinmaz_karti["durum"]["grup"].as_str(), tasinmaz_karti["bilgi"]["hisseler"].as_array().map(Vec::len)), (Some("uzere"), Some(1)), "{tasinmaz_karti}");
    c.execute("DELETE FROM haciz_zincir WHERE id = $1", &[&eski_z]).unwrap();

    // Son araç sorgusu "yok" dönerse üç araç da "sorguda yok" olur; hacizli olan uyarı taşır.
    sorgu(c, "arac", 0, "yok");
    let y = crate::icra_haciz_liste::haciz_listesi(c, &q(&[("tur", "arac")]), bugun).unwrap();
    let gruplar: Vec<&str> = y["satirlar"].as_array().unwrap().iter().map(|s| s["grup"].as_str().unwrap()).collect();
    assert_eq!(gruplar, vec!["yok"; 3], "{y}");
    assert_eq!(satir(&y, "35ABC123")["alan"][6]["m"], json!("Hacizli varlık sorguda yok"), "{y}");
    // Öteki görünümler etkilenmez; temizlik (sonraki senaryolar sorgu kayıtlarını saymasın).
    assert_eq!(crate::icra_haciz_liste::haciz_listesi(c, &[("birim".to_string(), "Haciz Listesi Denemesi".to_string())].into_iter().collect(), bugun).unwrap()["toplam"], json!(7));
    c.execute("DELETE FROM borclu_sorgu WHERE dosya_id = $1", &[&d1]).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(y: i32, a: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, a, d).unwrap()
    }

    fn zincir(id: i64, kalem: &str, grup: &'static str, konular: &[&str], ilk: NaiveDate) -> ZincirOzeti {
        ZincirOzeti {
            id,
            kalem: kalem.into(),
            grup,
            grup_etiket: grup.to_string(),
            konular: konular.iter().map(|s| s.to_string()).collect(),
            ilk_gun: Some(ilk),
            ..ZincirOzeti::default()
        }
    }

    fn varlik(tur: &'static str, k: Kayit, sorgu: NaiveDate) -> Varlik {
        Varlik { tur, k, sorgu_gunu: sorgu, onceki_gunu: None, degisim: Degisim::Ilk, onceki_haciz: None }
    }

    #[test]
    fn anahtarlar() {
        assert_eq!(plaka_anahtari("35 abc 123"), plaka_anahtari("35ABC123"));
        // Gerçek yazımlar (29.11.2026 verisi): sorgu ile tebligat muhatabı.
        for (sorgu, muhatap) in [
            ("T.C. ZİRAAT BANKASI A.Ş.", "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ"),
            ("T. GARANTİ BANKASI A.Ş.", "TÜRKİYE GARANTİ BANKASI ANONİM ŞİRKETİ"),
            ("TÜRKİYE HALK BANKASI A.Ş.", "TÜRKİYE HALK BANKASI ANONİM ŞİRKETİ GENEL MÜDÜRLÜĞÜ"),
            ("T. VAKIFLAR BANKASI T.A.O.", "TÜRKİYE VAKIFLAR BANKASI TÜRK ANONİM ORTAKLIĞI GENEL MÜDÜRLÜĞÜ"),
            ("AKBANK T.A.Ş.", "AKBANK TÜRK ANONİM ŞİRKETİ"),
            ("AKBANK T.A.Ş.", "AKBANK T.A.S"),
            ("QNB FİNANSBANK A.Ş.", "QNB BANK ANONİM ŞİRKETİ"),
            ("T. EKONOMİ BANKASI A.Ş.", "TÜRK EKONOMİ BANKASI ANONİM ŞİRKETİ"),
            ("T.O.M. KATILIM BANKASI A.Ş.", "T.O.M. KATILIM BANKASI ANONİM ŞİRKETİ"),
            ("KUVEYT TÜRK KATILIM BANKASI A.Ş.", "KUVEYT TÜRK KATILIM BANKASI ANONİM ŞİRKETİ"),
            ("TURKLAND BANK A.S.", "TURKLAND BANK ANONİM ŞİRKETİ"),
            ("T. İŞ BANKASI A.Ş.", "TÜRKİYE İŞ BANKASI ANONİM ŞİRKETİ"),
        ] {
            assert_eq!(banka_anahtari(sorgu), banka_anahtari(muhatap), "{sorgu} / {muhatap}");
            assert!(!banka_anahtari(sorgu).is_empty());
        }
        // Ayrı bankalar ayrı kalır.
        let ayri = ["T.C. ZİRAAT BANKASI A.Ş.", "ZİRAAT KATILIM BANKASI A.Ş.", "TÜRKİYE VAKIFLAR BANKASI T.A.O.", "VAKIF KATILIM BANKASI A.Ş.", "TÜRKİYE FİNANS KATILIM BANKASI A.Ş.",
                    "QNB BANK A.Ş.", "ENPARA BANK A.Ş.", "TURKISH BANK A.Ş.", "TURKLAND BANK A.Ş.", "ZİRAAT DİNAMİK BANKA A.Ş."];
        let tekil: HashSet<String> = ayri.iter().map(|a| banka_anahtari(a)).collect();
        assert_eq!(tekil.len(), ayri.len(), "{tekil:?}");
        assert_eq!(parsel_konu_anahtari("İZMİR / BORNOVA / ERZENE / 1234/5"), Some(tasinmaz_anahtari("İzmir", "Bornova", "ERZENE MAH.", "1234", "05")));
        assert_eq!(parsel_konu_anahtari("DENİZLİ / PAMUKKALE / YENİ KÖY / 1234 (bağımsız bölüm 3)"), Some(tasinmaz_anahtari("DENİZLİ", "PAMUKKALE", "YENİKÖY", "", "1234")));
        assert_eq!(parsel_konu_anahtari("yalnız iki / parça"), None);
        assert!(isveren_es(&isveren_anahtari("ÖRNEK GIDA SANAYİ VE TİCARET A.Ş."), &isveren_anahtari("ÖRNEK GIDA SAN. VE TİC. ANONİM ŞİRKETİ")));
        assert!(isveren_es(&isveren_anahtari("ÖRNEK GIDA"), &isveren_anahtari("ÖRNEK GIDA PAZARLAMA LTD. ŞTİ.")));
        assert!(!isveren_es(&isveren_anahtari("ÖRNEK"), &isveren_anahtari("ÖRNEK GIDA LTD")), "tek sözcük baş eşleşmesi sayılmaz");
        assert!(!isveren_es(&isveren_anahtari("ÖRNEK GIDA"), &isveren_anahtari("ÖRNEK GIDALAR LTD")));
        // SGK'nın bozuk boşluklu ve kısaltılmış unvanı ile tebligat / talep metnindeki açık unvan (14.12.2026).
        assert!(isveren_es(&isveren_anahtari("ASRINAY TU RİZM TAŞ.İNŞ.SAN.TİC.LTD.ŞTİ."),
                           &isveren_anahtari("ASRINAY TURİZM TAŞIMACILIK İNŞAAT SANAYİ VE TİCARET LİMİTED ŞİRKETİ")));
        assert!(isveren_es(&isveren_anahtari("S.S.KALABA K KÖYÜ TARIMSAL KALKINMA KOOP."),
                           &isveren_anahtari("SINIRLI SORUMLU KALABAK KÖYÜ TARIMSAL KALKINMA KOOPERATİFİ")));
        assert!(isveren_es(&isveren_anahtari("ASRINAY TU RİZM"), &isveren_anahtari("ASRINAY TURİZM TAŞIMACILIK LTD. ŞTİ.")), "baş, boşluk yok sayılarak");
        assert!(!isveren_es(&isveren_anahtari("ASRINAY TURİZM"), &isveren_anahtari("ASRINAY TURİZMCİLİK LTD")));
        assert!(!isveren_es(&isveren_anahtari("ASRINAY TU RİZM TAŞ."), &isveren_anahtari("ASRINAY TURİZM GIDA LTD.")));
        // Sütun anahtarları sorgu parametreleriyle çakışmaz; düzen bütün sütunları içerir.
        for s in SUTUNLAR.iter() {
            assert!(!["gorunum", "sira", "sirala", "yon", "sayfa", "boyut", "liste", "birim", "dosya_no", "alacakli", "borclu", "kume", "grup", "tg", "yil"].contains(&s.k), "{}", s.k);
            assert!(DUZEN.contains(&s.k), "{}", s.k);
        }
        assert!(GRUPLAR.iter().all(|g| g.1.chars().count() <= 16) && ACILIS_GRUPLARI.iter().all(|a| GRUPLAR.iter().any(|g| g.0 == *a)));
    }

    #[test]
    fn eski_ve_yeni_sorgu() {
        let k = |a: &str, haciz: Option<NaiveDate>, dustu: bool| Kayit { anahtar: a.into(), es: vec![a.into()], konu: a.into(), haciz, dustu, ..Kayit::default() };
        let (eski_gun, yeni_gun) = (g(2026, 6, 1), g(2026, 11, 20));
        // Tek sorgu: hepsi "ilk".
        let tek = karsilastir("arac", &[k("a", None, false)], yeni_gun, None);
        assert_eq!((tek.len(), tek[0].degisim, tek[0].onceki_gunu), (1, Degisim::Ilk, None));
        // İki sorgu: a aynı (önceki haczi geçerli), b yeni, c kayboldu (haczi düşmüştü: önceki haciz sayılmaz).
        let eski = [k("a", Some(g(2026, 3, 1)), false), k("c", Some(g(2024, 1, 1)), true)];
        let v = karsilastir("arac", &[k("a", None, false), k("b", None, false)], yeni_gun, Some((&eski, eski_gun)));
        let ozet: Vec<(&str, Degisim, Option<NaiveDate>)> = v.iter().map(|x| (x.k.anahtar.as_str(), x.degisim, x.onceki_haciz)).collect();
        assert_eq!(ozet, vec![("a", Degisim::Ayni, Some(g(2026, 3, 1))), ("b", Degisim::Yeni, None), ("c", Degisim::Kayboldu, None)]);
        assert!(v.iter().all(|x| x.sorgu_gunu == yeni_gun && x.onceki_gunu == Some(eski_gun)));
        // Önceki sorgudaki haczimiz yenisinde yok → yeniden + uyarı; yeni çıkan → konabilir; kaybolan → yok.
        let bugun = g(2026, 11, 29);
        let kararlar: Vec<Karar> = v.iter().map(|x| karar_ver(x, &[], bugun)).collect();
        assert_eq!(kararlar.iter().map(|x| x.grup).collect::<Vec<_>>(), vec!["yeniden", "konabilir", "yok"]);
        assert_eq!(kararlar[0].uyari[0].0, "kalkmis");
        assert!(kararlar[1].neden.starts_with("Bu sorguda ilk kez çıktı"));
        assert!(kararlar[2].uyari.is_empty(), "düşmüş haczi olan varlığın kaybolması uyarı değildir");
        // Hacizli varlık kaybolursa uyarı.
        let eski2 = [k("d", Some(g(2026, 9, 1)), false)];
        let kayip = karsilastir("arac", &[], yeni_gun, Some((&eski2, eski_gun)));
        let kr = karar_ver(&kayip[0], &[], bugun);
        assert_eq!((kr.grup, kr.uyari[0].0, kr.haciz), ("yok", "hacizli_kayip", Some(g(2026, 9, 1))));
    }

    #[test]
    fn arac_ve_tasinmaz_kararlari() {
        let bugun = g(2026, 11, 29);
        let sorgu = g(2026, 11, 20);
        let arac = |haciz: Option<NaiveDate>, dustu: bool| varlik("arac", Kayit { anahtar: "35abc123".into(), es: vec!["35abc123".into()], konu: "35 ABC 123".into(), haciz, dustu, sira: haciz.map(|_| 2), ..Kayit::default() }, sorgu);
        // Sorguda haczimiz yok, evrakta adım yok → konabilir.
        assert_eq!(karar_ver(&arac(None, false), &[], bugun).grup, "konabilir");
        // Sorguda geçerli haczimiz var, evrakta bu türde adım yok → hacizli + uyarı; son gün haciz + 12 ay.
        let k = karar_ver(&arac(Some(g(2026, 5, 10)), false), &[], bugun);
        assert_eq!((k.grup, k.haciz, k.son_gun, k.sira, k.uyari[0].0), ("hacizli", Some(g(2026, 5, 10)), Some(g(2027, 5, 10)), Some(2), "evrak_yok"));
        // Düşmesine 60 günden az kalan → düşmek üzere; son gün geçmişse (sorgu eski) → yeniden.
        assert_eq!(karar_ver(&arac(Some(g(2026, 1, 10)), false), &[], bugun).grup, "uzere");
        let gecmis = karar_ver(&arac(Some(g(2025, 11, 25)), false), &[], bugun);
        assert_eq!((gecmis.grup, gecmis.sira), ("yeniden", None), "{gecmis:?}");
        // Sorguya göre düşmüş.
        assert_eq!(karar_ver(&arac(Some(g(2024, 1, 1)), true), &[], bugun).grup, "yeniden");
        // Yakalama şerhiyle korunan haciz düşmez.
        let mut korumali = arac(Some(g(2024, 1, 1)), false);
        korumali.k.korumali = true;
        let kk = karar_ver(&korumali, &[], bugun);
        assert_eq!((kk.grup, kk.suresiz, kk.son_gun), ("hacizli", true, None));
        // Plakası eşleşen adım: karar bekleniyor → süreçte; reddedilmiş → yeniden; uygulanmış ama sorguda yok → uyarı.
        let z = |grup: &'static str, haciz: Option<NaiveDate>| ZincirOzeti { haciz_gunu: haciz, son_gun: haciz.and_then(haciz_son_gunu), ..zincir(7, "arac", grup, &["35 ABC 123"], g(2026, 11, 1)) };
        assert_eq!((karar_ver(&arac(None, false), &[z("karar", None)], bugun).grup, karar_ver(&arac(None, false), &[z("red", None)], bugun).grup), ("surecte", "yeniden"));
        let u = karar_ver(&arac(None, false), &[z("var", Some(g(2026, 11, 5)))], bugun);
        assert_eq!((u.grup, u.zincir, u.uyari[0].0), ("hacizli", Some(7), "sorguda_yok"));
        // Haciz sorgudan SONRA uygulanmışsa sorguda görünmemesi uyarı değildir.
        assert!(karar_ver(&arac(None, false), &[z("var", Some(g(2026, 11, 25)))], bugun).uyari.is_empty());
        // Evrak "düşmüş" diyor ama sorguda geçerli haczimiz var (yeni haciz) → sorgu esas.
        assert_eq!(karar_ver(&arac(Some(g(2026, 10, 1)), false), &[z("dustu", Some(g(2025, 1, 1)))], bugun).grup, "hacizli");
        // Konusu bilinmeyen adım: sorgudan önceyse konabilir (sorgu haczi göstermiyor), sonraysa belirsiz.
        let once = zincir(8, "arac", "okunmadi", &[], g(2026, 10, 1));
        let sonra = zincir(9, "arac", "islem", &[], g(2026, 11, 22));
        assert_eq!(karar_ver(&arac(None, false), &[once.clone()], bugun).grup, "konabilir");
        let b = karar_ver(&arac(None, false), &[once, sonra], bugun);
        assert_eq!((b.grup, b.zincir), ("belirsiz", Some(9)));
        // Başka plakanın adımı bu aracı etkilemez; başka türün adımı da.
        assert_eq!(karar_ver(&arac(None, false), &[zincir(1, "arac", "var", &["06 XYZ 789"], g(2026, 11, 25)), zincir(2, "banka", "islem", &[], g(2026, 11, 25))], bugun).grup, "konabilir");
        // Taşınmaz: parselden eşleşme.
        let tasinmaz = varlik("tasinmaz", Kayit { anahtar: "x".into(), es: vec![tasinmaz_anahtari("İZMİR", "BORNOVA", "ERZENE", "1234", "5")], ..Kayit::default() }, sorgu);
        let tz = ZincirOzeti { haciz_gunu: Some(g(2025, 12, 20)), son_gun: Some(g(2026, 12, 20)), ..zincir(3, "tasinmaz", "uzere", &["İZMİR / BORNOVA / ERZENE / 1234/5"], g(2025, 12, 15)) };
        let tk = karar_ver(&tasinmaz, &[tz], bugun);
        assert_eq!((tk.grup, tk.son_gun, tk.zincir), ("uzere", Some(g(2026, 12, 20)), Some(3)));
    }

    #[test]
    fn banka_maas_ve_oteki_kararlar() {
        let bugun = g(2026, 11, 29);
        let sorgu = g(2026, 11, 20);
        let banka = |ad: &str| varlik("banka", Kayit { anahtar: banka_anahtari(ad), es: vec![banka_anahtari(ad)], konu: ad.into(), ..Kayit::default() }, sorgu);
        let m = |ad: &str, sonuc: &str, cevap: &str, cevap_gunu: Option<NaiveDate>| MuhatapOzeti {
            ad: ad.into(),
            gun: Some(g(2026, 11, 2)),
            sonuc: sonuc.into(),
            sonuc_gunu: Some(g(2026, 11, 3)),
            cevapli: cevap_gunu.is_some(),
            cevap_gunu,
            cevap_sonucu: cevap.into(),
            cevap_tutari: None,
        };
        let z = |muhataplar: Vec<MuhatapOzeti>| ZincirOzeti { muhataplar, ..zincir(5, "banka", "islem", &[], g(2026, 11, 1)) };
        let ziraat = banka("T.C. ZİRAAT BANKASI A.Ş.");
        let uzun = "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ";
        // Hiç adım yok → konabilir. Başka bankaya gitmiş → yine konabilir.
        assert_eq!(karar_ver(&ziraat, &[], bugun).grup, "konabilir");
        assert_eq!(karar_ver(&ziraat, &[z(vec![m("AKBANK TÜRK ANONİM ŞİRKETİ", "edildi", "", None)])], bugun).grup, "konabilir");
        // Tebliğ edildi: cevap yok → süreçte; cevap okunmadı → hacizli; hesap var → hacizli; iade → yeniden; yolda → süreçte.
        let grup = |mu: MuhatapOzeti| karar_ver(&ziraat, &[z(vec![mu])], bugun);
        assert_eq!(grup(m(uzun, "edildi", "", None)).grup, "surecte");
        assert_eq!(grup(m(uzun, "edildi", "", Some(g(2026, 11, 10)))).grup, "hacizli");
        let var = grup(m(uzun, "edildi", "var", Some(g(2026, 11, 10))));
        assert_eq!((var.grup, var.haciz, var.zincir), ("hacizli", Some(g(2026, 11, 3)), Some(5)));
        assert_eq!((grup(m(uzun, "iade", "", None)).grup, grup(m(uzun, "yolda", "", None)).grup), ("yeniden", "surecte"));
        // Banka "hesap yok" demiş; sonraki sorguda hesap görünüyor → yeniden + uyarı. Cevap sorgudan sonraysa hacizli.
        let celiski = grup(m(uzun, "edildi", "yok", Some(g(2026, 11, 10))));
        assert_eq!((celiski.grup, celiski.uyari[0].0), ("yeniden", "cevap_celiski"));
        assert_eq!(grup(m(uzun, "edildi", "yok", Some(g(2026, 11, 25)))).grup, "hacizli");
        // Aynı bankaya iki tebligat: en yenisi geçerli.
        let eski = MuhatapOzeti { gun: Some(g(2025, 1, 1)), ..m(uzun, "iade", "", None) };
        assert_eq!(karar_ver(&ziraat, &[z(vec![eski, m(uzun, "edildi", "var", Some(g(2026, 11, 10)))])], bugun).grup, "hacizli");
        // Muhatabı ve konusu bilinmeyen banka adımı → belirsiz; reddedilmişse sayılmaz.
        assert_eq!(karar_ver(&ziraat, &[zincir(6, "banka", "islem", &[], g(2026, 1, 1))], bugun).grup, "belirsiz");
        assert_eq!(karar_ver(&ziraat, &[zincir(6, "banka", "red", &[], g(2026, 1, 1))], bugun).grup, "konabilir");
        // Talepte adı geçen banka (tebligat henüz yok): karar bekleniyor → süreçte.
        assert_eq!(karar_ver(&ziraat, &[zincir(6, "banka", "karar", &["T.C. ZİRAAT BANKASI A.Ş.", "AKBANK T.A.Ş."], g(2026, 11, 21))], bugun).grup, "surecte");
        // Maaş: muhataptan; kamu işverende KEP ile giden yazı.
        let isveren = |ad: &str, kamu: bool| varlik("maas", Kayit { anahtar: isveren_anahtari(ad), es: vec![isveren_anahtari(ad)], konu: ad.into(), kamu, ..Kayit::default() }, sorgu);
        let mz = |muhataplar: Vec<MuhatapOzeti>, kep: bool| ZincirOzeti { muhataplar, kep, ..zincir(4, "maas", "islem", &[], g(2026, 11, 1)) };
        assert_eq!(karar_ver(&isveren("ÖRNEK GIDA SANAYİ VE TİCARET A.Ş.", false), &[mz(vec![m("ÖRNEK GIDA SAN. VE TİC. A.Ş.", "edildi", "", None)], false)], bugun).grup, "surecte");
        assert_eq!(karar_ver(&isveren("BAŞKA İŞVEREN LTD. ŞTİ.", false), &[mz(vec![m("ÖRNEK GIDA SAN. VE TİC. A.Ş.", "edildi", "", None)], false)], bugun).grup, "konabilir");
        assert_eq!(karar_ver(&isveren("ÖRNEK İL MÜDÜRLÜĞÜ", true), &[mz(vec![], true)], bugun).grup, "surecte");
        assert_eq!(karar_ver(&isveren("ÖZEL İŞVEREN LTD", false), &[mz(vec![], true)], bugun).grup, "belirsiz");
        // Alacaklı olduğu dosya: daire + numaradan.
        let alacak = varlik("alacak", Kayit { anahtar: "a".into(), es: vec![ad_anahtari("İzmir 5. İcra Dairesi"), "2024/123".into()], ..Kayit::default() }, sorgu);
        assert_eq!(karar_ver(&alacak, &[zincir(2, "alacak", "var", &["İZMİR 5. İCRA DAİRESİ - 2024/123"], g(2026, 10, 1))], bugun).grup, "hacizli");
        assert_eq!(karar_ver(&alacak, &[zincir(2, "alacak", "var", &["İZMİR 5. İCRA DAİRESİ - 2024/999"], g(2026, 10, 1))], bugun).grup, "konabilir");
        assert_eq!(karar_ver(&alacak, &[zincir(2, "alacak", "okunmadi", &[], g(2026, 10, 1))], bugun).grup, "belirsiz");
        // SGK ve posta çeki tür düzeyindedir.
        let sgk = varlik("sgk", Kayit { anahtar: "sgk".into(), ..Kayit::default() }, sorgu);
        assert_eq!((karar_ver(&sgk, &[], bugun).grup, karar_ver(&sgk, &[zincir(1, "sgk", "var", &[], g(2026, 10, 1))], bugun).grup), ("konabilir", "hacizli"));
    }

    /// Gerçek verinin geçici kopyasında (yalnız sayılar yazdırılır; ad, plaka, dosya no yok):
    /// `CU_KOPYA_PG="host=127.0.0.1 port=54555 user=… dbname=…" cargo test --lib icra_haciz_varlik::tests::gercek_kopya_varlik -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_kopya_varlik() {
        let url = std::env::var("CU_KOPYA_PG").expect("CU_KOPYA_PG verilmeli");
        assert!(url.contains("port=54555"), "yalnız geçici kopyaya bağlanılır");
        let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
        println!("uygulanan şema sayısı: {}", crate::veritabani::sema_uygula(&mut c).unwrap());
        let bugun = chrono::Local::now().date_naive();
        let t0 = std::time::Instant::now();
        let k = crate::icra_haciz_liste::satirlari_oku(&mut c, bugun).unwrap();
        println!("VARLIKLAR: {} satır, {} dosya | okuma {:.2} sn (zincir {} satır)", k.varlik.len(), k.varlik.iter().map(|s| s.dosya).collect::<HashSet<_>>().len(), t0.elapsed().as_secs_f32(), k.tumu.len());
        let mut say: std::collections::BTreeMap<(String, &str), usize> = Default::default();
        let mut uyari: std::collections::BTreeMap<String, usize> = Default::default();
        let mut degisim: std::collections::BTreeMap<String, usize> = Default::default();
        for s in &k.varlik {
            *say.entry((s.tur.clone(), s.grup)).or_default() += 1;
            for u in &s.alan[6].deger {
                *uyari.entry(u.clone()).or_default() += 1;
            }
            *degisim.entry(s.alan[7].deger.first().cloned().unwrap_or_default()).or_default() += 1;
        }
        println!("  tür × grup: {say:?}");
        println!("  uyarılar: {uyari:?}");
        println!("  önceki sorguya göre: {degisim:?}");
        println!("  zincire bağlanan satır: {} | son günü olan: {} | sırası olan: {}", k.varlik.iter().filter(|s| s.zincir > 0).count(),
                 k.varlik.iter().filter(|s| s.alan[5].sayi.is_some()).count(), k.varlik.iter().filter(|s| s.alan[3].sayi.is_some()).count());
        // Bankada "hacizli" sayılan ihbarnamelerin yaşı (tebliğ gününden bugüne).
        let mut yas: std::collections::BTreeMap<&str, usize> = Default::default();
        for s in k.varlik.iter().filter(|s| s.tur == "banka" && s.grup == "hacizli") {
            let gun = s.alan[4].sayi.map(|n| i64::from(chrono::Datelike::num_days_from_ce(&bugun)) - n);
            *yas.entry(match gun {
                None => "günü yok",
                Some(n) if n <= 90 => "0-90 gün",
                Some(n) if n <= 365 => "91-365 gün",
                Some(n) if n <= 730 => "1-2 yıl",
                _ => "2 yıldan eski",
            })
            .or_default() += 1;
        }
        println!("  banka hacizli, tebliğin yaşı: {yas:?}");
        println!("  istek durumu: {:?}", {
            let mut m: std::collections::BTreeMap<&str, HashSet<i64>> = Default::default();
            for s in &k.varlik {
                m.entry(if s.istek.is_empty() { "istek atılır" } else { s.istek }).or_default().insert(s.dosya);
            }
            m.into_iter().map(|(a, b)| (a, b.len())).collect::<Vec<_>>()
        });
    }
}
