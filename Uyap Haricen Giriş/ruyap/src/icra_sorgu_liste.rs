//! İcra Takip Süreçleri → "Sorgu" sekmesi (28.11.2026; plan `Desktop\süreçler\sorgu haciz satış sekmeleri.md`).
//!
//! Her satır bir BORÇLUDUR (dosya × borçlu); sütunlar sorgu türleridir ve o borçlunun O DOSYADAKİ son sorgusunu
//! gösterir. Sekme UYAP'a istek atmaz: bütün bilgi büro veritabanından okunur (`borclu_sorgu` ve alt tabloları).
//!
//! Kapsam (kullanıcı kararları 28.11.2026):
//!   • alacaklı vekili olduğumuz, açık, "İcra Dosyası" türündeki dosyalar (MTS'den gelenler dahil; MTS, talimat ve
//!     iflas dosyaları yok — MTS'de sorgu ve haciz yapılmaz);
//!   • dosya ve borçlu aktif (pasif / beklemede olan sorgulanmaz);
//!   • kesinleşme ([`kesinlesme_karari`]; kullanıcı kararları 29.11.2026: veri toplu görünsün, iş toplu yönetilsin,
//!     en az tık ve en az UYAP işlemiyle). Her borçlu listede GÖRÜNÜR; dört durum grubu istek davranışını söyler:
//!       – "Kesinleşmesi belirsiz" (`Satir::denetlenecek`): kesinleştiği bilinmiyor ama olabilir. Sorgu planına
//!         KENDİLİĞİNDEN girer: iş, dosyayı UYAP'tan alırken kesinleşmeyi orada denetler (dosya başına 1 istek);
//!         kesinleşmişse Kesinleştirme sekmesindeki değeri de günceller ve sorar, değilse başka istek atmaz;
//!       – "Kesinleşmemiş" (`engel`): kesinleşmediği KESİN biliniyor ([`Bekleme`]: süre işliyor, tebligat
//!         sonuçlanmamış, UYAP'ta yakın zamanda kesinleşmediği görülmüş): hiç istek atılmaz;
//!       – "İtirazlı / durdurulmuş" (`engel`): itiraz, durdurma ve elle konan durumlar (konkordato, vefat, vasi,
//!         tehir-i icra, iflas): hiç istek atılmaz;
//!       – "Pasif / beklemede" (`engel`): dosyası ya da kendisi pasife / beklemeye alınmış: hiç istek atılmaz.
//!     Sorgulanabilir borçlu: UYAP'ta kesinleştiği kayıtlı, ya da UYAP durumu hiç okunmamış ve programın hesabıyla
//!     süresi dolmuş (sorgu adımı her dosyada önce UYAP'taki kesinleşmeyi okur);
//!   • ipotek ve rehin takipleri YOK: bu dosyalarda başka malvarlığı sorgulanıp işlem yapılamaz ([`ipotek_rehin_mi`]);
//!   • her dosya AYRI sorgulanır: aynı kişi başka dosyamızda yeni sorgulanmış olsa bile o sonuç buraya taşınmaz,
//!     çünkü haciz her dosyadan ayrı uygulanır.
//!
//! Daire kümeleri ayrıdır ([`kume_bul`]): Genel, Abonelik, Banka (üstte küme düğmeleri; `kume` süzgeci).
//!
//! Durum (grup) önceliği, standart sorgu kümesine göre ([`grup_bul`]): sorgu sırasında bekleyen kalemi var → sırada
//! (`icra_sorgu_sira`) → hiç sonuç yok → sorgulanmadı (yalnız hata / ret varsa "sorgulanamadı") → kümede
//! sorgulanmamış tür var → eksik → sonuçlardan biri tazelik süresinden eski → eskidi → en az bir türde kayıt var →
//! varlık bulundu, yoksa bulunamadı. Tazelik süresi varsayılan 30 gün; kullanıcı Ayarlar'dan değiştirir (`buro_ayar`
//! anahtarı [`AYAR`]).
//!
//! Uçlar (`/__cu__/veri/…`, `icra_api::dagit`):
//!   GET  sorgu_listesi  ?<süzgeçler>&sirala=&yon=&sayfa=&boyut= — satırlar + adetli seçenekler (gruplar, kümeler);
//!                       hücrelerde sırada bekleyen sorgu işareti, `sira_bekleyen` (sıradaki kalem sayısı)
//!   GET  sorgu_ayarlari — tazelik süresi ve standart sorgu kümesi
//!   POST sorgu_ayarlari {tazelik_gun, standart?: [tür]}

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_api::{haric_listesi, metin_uyar, secenek_sinirli, AYRAC, SECENEK_SINIRI};
use crate::icra_dosyalar::{kayitli_rol, tr_sira_anahtari, AYLAR};
use crate::icra_tebligat::tr_kucuk;
use crate::icra_veri::KesinlesmeDurumu;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

// ── Sabitler ve ayar ────────────────────────────────────────────────────────────────────────────

/// `buro_ayar` anahtarı: `{"tazelik_gun": 30, "standart": ["banka", …]}`.
pub const AYAR: &str = "sorgu_ayarlari";
pub const TAZELIK_VARSAYILAN: i64 = 30;
const TAZELIK_EN_COK: i64 = 3650;

/// Sekmenin sorgu sütunları (sıra = tablo sütunları): (tür kodu, ad). Kodlar `borclu_sorgu::TURLER` ile aynıdır;
/// MERNİS adres sorgusudur, Kesinleştirme sekmesinde durur.
pub const TURLER: [(&str, &str); 8] = [
    ("banka", "Banka"),
    ("arac", "Araç"),
    ("tapu", "Tapu"),
    ("sgk", "SGK"),
    ("sgk_haciz", "SGK Haciz"),
    ("posta_ceki", "Posta Çeki"),
    ("firma", "Firma"),
    ("icra_dosyasi", "İcra Dosyası"),
];
/// Toplu sorguda öncelik sırası (kullanıcı kararı 28.11.2026): hak harcamayan ve en çok işe yarayan önce.
pub const ONCELIK: [&str; 8] = ["sgk", "arac", "tapu", "banka", "sgk_haciz", "posta_ceki", "firma", "icra_dosyasi"];

/// Durum grupları (sırası üstteki kartların sırası).
pub const GRUPLAR: [(&str, &str); 11] = [
    ("sorgulanmadi", "Sorgulanmadı"),
    ("eksik", "Eksik sorgu"),
    ("sirada", "Sırada"),
    ("var", "Varlık bulundu"),
    ("yok", "Varlık bulunamadı"),
    ("eski", "Sorgu eskidi"),
    ("engel", "Sorgulanamadı"),
    // Kesinleştiği bilinmeyen ama olabilecek borçlu: iş, dosyayı UYAP'tan alırken kesinleşmeyi orada denetler.
    ("belirsiz", "Kesinleşmesi belirsiz"),
    // İstek atılmayan borçlular (kullanıcı kararları 29.11.2026): görünürler, sorgulanmazlar.
    ("kesinlesmemis", "Kesinleşmemiş"),
    ("durmus", "İtirazlı / durdurulmuş"),
    ("pasif", "Pasif / beklemede"),
];
pub const KUMELER: [(&str, &str); 3] = [("genel", "Genel"), ("abonelik", "Abonelik"), ("banka", "Banka")];

pub fn grup_etiketi(kod: &str) -> &'static str {
    GRUPLAR.iter().find(|g| g.0 == kod).map(|g| g.1).unwrap_or("(bilinmiyor)")
}

/// Sorgu hücresinin süzgeç etiketi.
fn hucre_etiketi(kod: &str) -> &'static str {
    match kod {
        "var" => "Kayıt var",
        "yok" => "Kayıt yok",
        "engel" => "Sorgulanamadı",
        "yapilmaz" => "Yapılmaz (kurum borçlu)",
        _ => "Sorgulanmadı",
    }
}

fn tur_mu(k: &str) -> bool {
    TURLER.iter().any(|t| t.0 == k)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ayar {
    /// Bundan eski sonuç "sorgu eskidi" sayılır.
    pub tazelik_gun: i64,
    /// Her borçluda bulunması beklenen sorgu türleri ("eksik sorgu" buna göre hesaplanır).
    pub standart: Vec<&'static str>,
}

impl Default for Ayar {
    fn default() -> Self {
        Ayar { tazelik_gun: TAZELIK_VARSAYILAN, standart: TURLER.iter().map(|t| t.0).collect() }
    }
}

/// Kayıtlı ayar (eksik ya da geçersiz alanlar varsayılana düşer).
pub fn ayar_coz(v: &Value) -> Ayar {
    let tazelik_gun = v["tazelik_gun"].as_i64().filter(|n| (1..=TAZELIK_EN_COK).contains(n)).unwrap_or(TAZELIK_VARSAYILAN);
    let secilen: Vec<&'static str> = v["standart"]
        .as_array()
        .map(|a| TURLER.iter().map(|t| t.0).filter(|k| a.iter().any(|x| x.as_str() == Some(*k))).collect())
        .unwrap_or_default();
    Ayar { tazelik_gun, standart: if secilen.is_empty() { Ayar::default().standart } else { secilen } }
}

fn ayar_oku<C: GenericClient>(c: &mut C) -> Result<Ayar, String> {
    let kayit = c
        .query_opt("SELECT deger FROM buro_ayar WHERE anahtar = $1", &[&AYAR])
        .map_err(hata)?
        .map(|s| s.get::<_, Value>(0))
        .unwrap_or(Value::Null);
    Ok(ayar_coz(&kayit))
}

/// Ayarlar → Sorgu: tazelik süresi ve standart sorgu kümesi.
pub fn ayarlar<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let a = ayar_oku(c)?;
    Ok(json!({
        "tazelik_gun": a.tazelik_gun, "tazelik_varsayilan": TAZELIK_VARSAYILAN, "standart": a.standart,
        "turler": TURLER.iter().map(|t| json!({"kod": t.0, "ad": t.1})).collect::<Vec<_>>(), "oncelik": ONCELIK,
    }))
}

pub fn ayarlar_yaz<C: GenericClient>(c: &mut C, g: &Value) -> Result<Value, String> {
    let gun = g["tazelik_gun"].as_i64().ok_or("Tazelik süresi (gün) girilmedi.")?;
    if !(1..=TAZELIK_EN_COK).contains(&gun) {
        return Err(format!("Tazelik süresi 1 ile {TAZELIK_EN_COK} gün arasında olmalı."));
    }
    let standart: Vec<&'static str> = match g.get("standart") {
        None | Some(Value::Null) => ayar_oku(c)?.standart,
        Some(Value::Array(a)) => {
            let mut v: Vec<&'static str> = Vec::new();
            for x in a {
                let k = x.as_str().ok_or("Sorgu türü geçersiz.")?;
                let t = TURLER.iter().find(|t| t.0 == k).ok_or_else(|| format!("Sorgu türü geçersiz: {k}"))?;
                if !v.contains(&t.0) {
                    v.push(t.0);
                }
            }
            if v.is_empty() {
                return Err("Standart sorgu kümesinde en az bir tür olmalı.".into());
            }
            // Kayıt sırası tablo sırasıdır.
            TURLER.iter().map(|t| t.0).filter(|k| v.contains(k)).collect()
        }
        _ => return Err("Standart sorgu kümesi liste olmalı.".into()),
    };
    c.execute(
        "INSERT INTO buro_ayar (anahtar, deger) VALUES ($1, $2)
         ON CONFLICT (anahtar) DO UPDATE SET deger = EXCLUDED.deger, guncellendi = now()",
        &[&AYAR, &json!({"tazelik_gun": gun, "standart": standart})],
    )
    .map_err(hata)?;
    ayarlar(c)
}

// ── Sınıflama (saf) ─────────────────────────────────────────────────────────────────────────────

/// Daire kümesi: adında "abonelik" geçen daireler Abonelik, "banka" geçenler Banka, ötekiler Genel.
pub fn kume_bul(birim: &str) -> &'static str {
    let b = tr_kucuk(birim);
    if b.contains("abonelik") {
        "abonelik"
    } else if b.contains("banka") {
        "banka"
    } else {
        "genel"
    }
}

/// Sekmenin dosya süzgeci: açık, "İcra Dosyası" türündeki icra dosyaları (MTS, talimat ve iflas dosyaları yok).
pub(crate) const UYGUN: &str = "d.yargi_turu = 2 AND d.durum_kod = 0 AND d.tur_kod = 35";

/// Borçlunun (dosya düzeyinde: dosyanın) Sorgu / Haciz kapsamı dışında kalma nedeni.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Disi {
    /// Takibi kesinleşmemiş: kesinleşme bekliyor, hiç hesaplanamadı ya da UYAP'ta kesinleşmediği okundu.
    Kesinlesmemis,
    /// Takip durmuş: itiraz, "Durdurulmuş : X" dosya durumu, elle konkordato / vefat / vasi / tehir-i icra.
    Durmus,
    /// Dosya ya da borçlu pasif / beklemede.
    Pasif,
    /// İpotek / rehin takibi.
    IpotekRehin,
    /// Alacaklı vekili olmadığımız dosya.
    AlacakliDegiliz,
    /// Rolümüz bilinmiyor (taraf bilgileri / avukat adı eksik).
    RolBilinmiyor,
    /// Açık "İcra Dosyası" değil (kapalı, MTS, talimat, iflas) ya da borçlusu kayıtlı değil. Yalnız dosya düzeyinde.
    Tur,
}

impl Disi {
    /// Kapsama yakınlık sırası (küçük = daha yakın): dosyanın nedeni, borçlularının nedenlerinden en yakın olanıdır.
    fn sira(self) -> u8 {
        match self {
            Disi::Kesinlesmemis => 0,
            Disi::Durmus => 1,
            Disi::Pasif => 2,
            Disi::IpotekRehin => 3,
            Disi::AlacakliDegiliz => 4,
            Disi::RolBilinmiyor => 5,
            Disi::Tur => 6,
        }
    }
}

/// Takip bu borçlu için durmuş mu (`dosya_taraf.kesinlesme_durumu`): itiraz, durdurulmuş dosya ("durd_…"), elle
/// konkordato / vefat / vasi / tehir-i icra.
pub fn durmus_mu(kesinlesme_durumu: &str) -> bool {
    use KesinlesmeDurumu as K;
    kesinlesme_durumu.starts_with("durd_")
        || [K::Itiraz, K::Konkordato, K::Vefat, K::Vasi, K::TehiriIcra].iter().any(|k| k.kod() == kesinlesme_durumu)
}

/// Kesinleşme kuralı (kullanıcı kararı 29.11.2026): takibi itirazlı, durdurulmuş ya da kesinleşmemiş borçlu sorgu ve
/// haciz kapsamına girmez. Kapsamdaysa `None`.
///   • durmuş takip ([`durmus_mu`]) her durumda dışarıda — UYAP'ta kesinleştiği kayıtlı olsa bile (kesinleştikten
///     sonra durdurulmuş dosya);
///   • UYAP'ta kesinleştiği kayıtlıysa kapsamda;
///   • UYAP'ta kesinleşmediği OKUNMUŞSA dışarıda, programın hesabı "kesinleşti" dese de (süre dolmuş ama daire
///     kesinleştirmemiş: UYAP sorguyu reddeder; yeri Kesinleştirme sekmesidir);
///   • UYAP durumu hiç okunmamışsa programın hesabına bakılır (süresi dolmuşsa kapsamda; sorgu işi ilk adımda UYAP'a
///     sorar ve sonucu yazar).
pub fn kesinlesme_disi(uyap_kesinlesti: Option<bool>, kesinlesme_durumu: &str) -> Option<Disi> {
    if durmus_mu(kesinlesme_durumu) {
        return Some(Disi::Durmus);
    }
    match uyap_kesinlesti {
        Some(true) => None,
        Some(false) => Some(Disi::Kesinlesmemis),
        None if kesinlesme_durumu == KesinlesmeDurumu::Kesinlesti.kod() => None,
        None => Some(Disi::Kesinlesmemis),
    }
}

/// Kesinleşmemiş görünen borçluda kesinleşmenin UYAP'ta denetlenmesini GEREKSİZ kılan kesin bilgi (istek atılmaz).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bekleme {
    /// Tebliğ günü biliniyor, kesinleşme süresi henüz dolmamış.
    SureIsliyor,
    /// Ödeme emri tebliğ edilemedi / dağıtımda / yeniden tebliğ bekliyor.
    Tebligat,
    /// UYAP'ta kesinleşmediği son [`YENIDEN_DENETIM_GUN`] gün içinde okundu.
    UyaptaGoruldu,
}

/// UYAP'ta kesinleşmediği okunan borçlu bu kadar gün yeniden denetlenmez (iş her çalıştığında aynı dosyaya boşuna istek
/// atmasın); süre dolunca yeniden "belirsiz" olur ve iş sırasında bir kez daha denetlenir.
pub const YENIDEN_DENETIM_GUN: i64 = 7;

/// Ödeme emrinin tebliğ EDİLMEDİĞİ bilinen tebliğ durumları (`dosya_taraf.tebligat_durumu`).
const TEBLIG_EDILMEMIS: [&str; 5] = ["iade", "dagitimda", "mernis_yok", "yeniden_teblig_talep_edilecek", "yeniden_teblig_talep_edildi"];

/// Borçlunun kesinleşmeyle ilgili kayıtlı bilgisi (`dosya_taraf`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KesinlesmeBilgisi {
    /// UYAP kesinleşme kaydı: kesinleşti / kesinleşmediği okundu / hiç okunmadı; ve okunduğu gün.
    pub uyap: Option<bool>,
    pub uyap_gunu: Option<NaiveDate>,
    /// Programdaki durum (`kesinlesme_durumu`) ve günü ("bekliyor"da: kesinleşebileceği gün).
    pub durum: String,
    pub tarih: Option<NaiveDate>,
    /// Ödeme emrinin tebliğ durumu.
    pub tebligat: String,
}

/// İstek kararı: borçluya istek atılır mı; atılacaksa önce kesinleşme UYAP'ta denetlenecek mi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Karar {
    /// İstek atılmama nedeni (`None`: istek atılabilir).
    pub engel: Option<Disi>,
    /// Kesinleştiği bilinmiyor ama olabilir: iş, dosyayı UYAP'tan alırken kesinleşmeyi orada denetler; kesinleşmişse sürer.
    pub denetlenecek: bool,
    /// `engel == Kesinlesmemis` ise denetimin neden gereksiz olduğu.
    pub bekleme: Option<Bekleme>,
}

impl Karar {
    fn engelli(n: Disi) -> Karar {
        Karar { engel: Some(n), ..Karar::default() }
    }
}

/// Kesinleşmemiş görünen borçluda UYAP denetimini gereksiz kılan kesin bilgi var mı ([`Bekleme`]).
pub fn denetim_engeli(k: &KesinlesmeBilgisi, bugun: NaiveDate) -> Option<Bekleme> {
    if k.uyap == Some(false) && k.uyap_gunu.is_some_and(|g| (bugun - g).num_days() < YENIDEN_DENETIM_GUN) {
        return Some(Bekleme::UyaptaGoruldu);
    }
    if k.durum == KesinlesmeDurumu::KesinlesmeBekliyor.kod() && k.tarih.is_some_and(|t| t > bugun) {
        return Some(Bekleme::SureIsliyor);
    }
    if TEBLIG_EDILMEMIS.contains(&k.tebligat.as_str()) {
        return Some(Bekleme::Tebligat);
    }
    None
}

/// Kesinleşmeye göre istek kararı (kullanıcı kararları 29.11.2026: en az tık, en az UYAP işlemi).
///   • durmuş takip → istek yok;
///   • kesinleşmiş ([`kesinlesme_disi`] `None`) → istek atılır;
///   • kesinleşmemiş görünüyor ve kesin bir bekleme nedeni var ([`denetim_engeli`]) → istek yok;
///   • kesinleşmemiş görünüyor ama belirsiz → `denetlenecek`: iş dosyayı UYAP'tan alırken kesinleşmeyi orada denetler.
pub fn kesinlesme_karari(k: &KesinlesmeBilgisi, bugun: NaiveDate) -> Karar {
    match kesinlesme_disi(k.uyap, &k.durum) {
        None => Karar::default(),
        Some(Disi::Durmus) => Karar::engelli(Disi::Durmus),
        Some(_) => match denetim_engeli(k, bugun) {
            Some(b) => Karar { engel: Some(Disi::Kesinlesmemis), denetlenecek: false, bekleme: Some(b) },
            None => Karar { engel: None, denetlenecek: true, bekleme: None },
        },
    }
}

/// İstek kuralının tamamı, TEK YERDE: Sorgu sekmesinin satırları ([`satirlari_oku`]) ve dosya düzeyindeki haciz kapsamı
/// ([`dosya_kapsami`]) bunu kullanır. `rol`: dosyadaki rolümüz ([`kayitli_rol`]; boş = bilinmiyor).
#[allow(clippy::too_many_arguments)]
fn karar_ver(
    rol: &str,
    birim: &str,
    takip_yolu: &str,
    takip_sekli: &str,
    dosya_islem: &str,
    borclu_islem: &str,
    k: &KesinlesmeBilgisi,
    bugun: NaiveDate,
) -> Karar {
    match rol {
        "alacakli" => {}
        "" => return Karar::engelli(Disi::RolBilinmiyor),
        _ => return Karar::engelli(Disi::AlacakliDegiliz),
    }
    if ipotek_rehin_mi(birim, takip_yolu, takip_sekli) {
        return Karar::engelli(Disi::IpotekRehin);
    }
    if dosya_islem != "aktif" || borclu_islem != "aktif" {
        return Karar::engelli(Disi::Pasif);
    }
    kesinlesme_karari(k, bugun)
}

/// İpotek / rehin takibi mi (kullanıcı kararı 28.11.2026: hangi dairede açılmış olursa olsun bu dosyalarda başka
/// malvarlığı sorgulanıp işlem yapılamaz)? Gayrimenkul Satış daireleri; takip yolu rehnin / ipoteğin paraya
/// çevrilmesi; takip şekli Örnek 6 (ipotek, ilamlı), Örnek 8 (taşınır rehni), Örnek 9 (ipotek, ilamsız).
/// Rehin açığı belgesine dayanan takip genel haciz yoludur: kapsamda kalır.
pub fn ipotek_rehin_mi(birim: &str, takip_yolu: &str, takip_sekli: &str) -> bool {
    if tr_kucuk(birim).contains("gayrimenkul sat") {
        return true;
    }
    let yol = tr_kucuk(takip_yolu);
    if yol.contains("rehn") || yol.contains("rehin") || yol.contains("ipote") {
        return true;
    }
    // `tr_kucuk` Türkçe harfleri de sadeleştirir ("Örnek 9" → "ornek 9").
    let sekil = tr_kucuk(takip_sekli);
    ["ornek 6", "ornek 8", "ornek 9"].contains(&sekil.trim())
}

/// Bir sorgu türünün o borçludaki son sonucu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hucre {
    /// Sorgu kaydının kimliği (`borclu_sorgu.id`; tür listeleri kayıtları bununla okur).
    pub id: i64,
    /// var | yok | engel (UYAP hata verdi ya da reddetti).
    pub durum: &'static str,
    /// Kısa özet ("5", "2 taşınmaz", "4/A çalışan").
    pub ozet: String,
    pub zaman: String,
    /// Sorgunun üstünden geçen gün.
    pub gun: i64,
    pub hata: String,
}

#[derive(Debug, Clone)]
pub struct Satir {
    pub bag: i64,
    pub dosya: i64,
    pub birim: String,
    pub dosya_no: String,
    pub(crate) yil: i32,
    pub(crate) sira_no: i32,
    pub acilis: Option<NaiveDate>,
    pub alacaklilar: Vec<String>,
    pub borclu: String,
    /// Tüzel kişi borçlu (Firma sorgusu yapılmaz).
    pub kurum: bool,
    pub kume: &'static str,
    /// Takibin kesinleştiği UYAP'tan mı biliniyor (değilse programın hesabı).
    pub uyap: bool,
    /// İstek atılmama nedeni: takibi kesinleşmemiş (kesin), durmuş (itiraz / durdurma / elle durum) ya da pasif.
    /// `None` = istek atılabilir.
    pub engel: Option<Disi>,
    /// Kesinleştiği bilinmiyor ama olabilir: sorgu planına girer; iş, dosyayı UYAP'tan alırken kesinleşmeyi denetler.
    pub denetlenecek: bool,
    /// `engel == Kesinlesmemis` ise denetimin neden gereksiz olduğu.
    pub bekleme: Option<Bekleme>,
    /// Kesinleşmeyle ilgili kayıtlı bilgi (gösterim için).
    pub kb: KesinlesmeBilgisi,
    /// Pasif satırda işlem durumu: (dosyanın, borçlunun).
    pub islem: (String, String),
    pub sorgu: HashMap<&'static str, Hucre>,
    /// Sorgu sırasında bekleyen türler → bekleme nedeni ("hak bitti (28.11.2026)"; yeni eklenende boş).
    pub sirada: HashMap<&'static str, String>,
    /// Dosyanın bugün kalan ücretsiz sorgu hakkı (bugün sorgu yapılmadıysa bilinmez: tam hak varsayılır).
    pub hak: Option<i32>,
    pub grup: &'static str,
    /// Dosyada vekil olan avukatlarımız (`avukat.id`; çok avukatlı oturum) ve görünen adları (sıralama).
    pub avukatlar: Vec<i64>,
    pub avukat_ad: String,
}

/// Sorgu hücresinin kodu: var | yok | engel | sorgulanmadi | yapilmaz (kurum borçluda Firma).
pub fn hucre_kodu(s: &Satir, tur: &str) -> &'static str {
    if tur == "firma" && s.kurum {
        return "yapilmaz";
    }
    s.sorgu.get(tur).map(|h| h.durum).unwrap_or("sorgulanmadi")
}

/// Satırın durum grubu (bkz. modül notu).
pub fn grup_bul(s: &Satir, a: &Ayar) -> &'static str {
    // İstek atılmayan borçlu kendi grubundadır (eski sonuçları olsa da "sorgulanacaklar" arasında sayılmaz).
    match s.engel {
        Some(Disi::Durmus) => return "durmus",
        Some(Disi::Pasif) => return "pasif",
        Some(_) => return "kesinlesmemis",
        None => {}
    }
    if !s.sirada.is_empty() {
        return "sirada";
    }
    if s.denetlenecek {
        return "belirsiz";
    }
    let ilgili: Vec<&str> = a.standart.iter().copied().filter(|t| !(*t == "firma" && s.kurum)).collect();
    let hucreler: Vec<&Hucre> = ilgili.iter().filter_map(|t| s.sorgu.get(*t)).collect();
    let dolu: Vec<&Hucre> = hucreler.iter().copied().filter(|h| h.durum != "engel").collect();
    if dolu.is_empty() {
        return if hucreler.is_empty() { "sorgulanmadi" } else { "engel" };
    }
    if dolu.len() < ilgili.len() {
        return "eksik";
    }
    if dolu.iter().any(|h| h.gun > a.tazelik_gun) {
        return "eski";
    }
    if dolu.iter().any(|h| h.durum == "var") {
        "var"
    } else {
        "yok"
    }
}

impl Satir {
    /// Kesinleşme / istek durumunun kullanıcıya gösterilen metni (durum hücresinin açıklaması).
    pub fn kesinlesme_metni(&self) -> String {
        let gun = |g: Option<NaiveDate>| g.map(|g| g.format("%d.%m.%Y").to_string());
        let okuma = |on: &str| match gun(self.kb.uyap_gunu) {
            Some(g) => format!("{on} (UYAP'tan {g} günü okundu)"),
            None => on.to_string(),
        };
        match (self.engel, self.bekleme) {
            (Some(Disi::Pasif), _) => {
                let ne = if self.islem.0 != "aktif" { ("Dosya", &self.islem.0) } else { ("Borçlu", &self.islem.1) };
                format!("{} {}", ne.0, if ne.1 == "beklemede" { "beklemeye alınmış" } else { "pasife alınmış" })
            }
            (Some(Disi::Durmus), _) => crate::icra_durum::kesinlesme_metni(&self.kb.durum, None),
            (Some(_), Some(Bekleme::UyaptaGoruldu)) => okuma("UYAP'ta takip kesinleşmemiş"),
            (Some(_), Some(Bekleme::SureIsliyor)) => match gun(self.kb.tarih) {
                Some(g) => format!("Süre işliyor (kesinleşebileceği gün {g})"),
                None => "Süre işliyor".into(),
            },
            (Some(_), Some(Bekleme::Tebligat)) => {
                format!("Tebligat sonuçlanmadı ({})", crate::icra_veri::TebligatDurumu::etiket_bul(&self.kb.tebligat))
            }
            (Some(_), None) => "Kesinleşmemiş".into(),
            (None, _) if self.denetlenecek && self.kb.uyap == Some(false) => {
                okuma("Kesinleşmesi belirsiz: UYAP'ta kesinleşmemişti; sorguda yeniden denetlenir")
            }
            (None, _) if self.denetlenecek => "Kesinleşmesi belirsiz: sorguda önce UYAP'ta denetlenir".into(),
            (None, _) if self.uyap => okuma("UYAP'ta kesinleşti"),
            (None, _) => "Programın hesabıyla kesinleşti (UYAP'tan okunmadı)".into(),
        }
    }

    /// En yeni sorgunun üstünden geçen gün (hiç sorgu yoksa None).
    fn son_gun(&self) -> Option<i64> {
        self.sorgu.values().map(|h| h.gun).min()
    }

    fn degerler(&self, k: &str) -> Vec<String> {
        let bir = |x: &str| vec![x.to_string()];
        let yil = |g: Option<NaiveDate>| vec![g.map(|g| g.year().to_string()).unwrap_or_default()];
        let ay = |g: Option<NaiveDate>| vec![g.map(|g| g.month().to_string()).unwrap_or_default()];
        if tur_mu(k) {
            return bir(hucre_kodu(self, k));
        }
        match k {
            "birim" => bir(&self.birim),
            "dosya_no" => bir(&self.dosya_no),
            "alacakli" => self.alacaklilar.clone(),
            "borclu" => bir(&self.borclu),
            "kume" => bir(self.kume),
            "grup" => bir(self.grup),
            "avukat" => crate::avukat_veri::avukat_degerleri(&self.avukatlar),
            "yil" => vec![if self.yil > 0 { self.yil.to_string() } else { String::new() }],
            "acilis_yil" => yil(self.acilis),
            "acilis_ay" => ay(self.acilis),
            _ => Vec::new(),
        }
    }

    fn json(&self, a: &Ayar) -> Value {
        let sorgu: serde_json::Map<String, Value> = TURLER
            .iter()
            .map(|(k, _)| {
                let mut v = match (hucre_kodu(self, k), self.sorgu.get(k)) {
                    ("yapilmaz", _) => json!({"durum": "yapilmaz"}),
                    (_, Some(h)) => json!({"durum": h.durum, "ozet": h.ozet, "zaman": h.zaman, "gun": h.gun,
                                           "eski": h.durum != "engel" && h.gun > a.tazelik_gun, "hata": h.hata}),
                    _ => json!({"durum": "sorgulanmadi"}),
                };
                if let Some(neden) = self.sirada.get(k) {
                    v["sirada"] = json!(true);
                    v["sira_neden"] = json!(neden);
                }
                (k.to_string(), v)
            })
            .collect();
        json!({
            "bag": self.bag, "dosya": self.dosya, "birim": self.birim, "dosya_no": self.dosya_no,
            "acilis_tarihi": self.acilis.map(|d| d.to_string()), "alacaklilar": self.alacaklilar, "borclu": self.borclu,
            "kurum": self.kurum, "kume": self.kume, "uyap_kesinlesti": self.uyap, "sorgu": sorgu, "son_gun": self.son_gun(),
            "hak": self.hak, "grup": self.grup, "grup_etiket": grup_etiketi(self.grup),
            "engel": self.engel.map(|n| match n {
                Disi::Durmus => "durmus",
                Disi::Pasif => "pasif",
                _ => "kesinlesmemis",
            }),
            "kesinlesme_metni": self.kesinlesme_metni(), "denetlenecek": self.denetlenecek,
            "avukatlar": self.avukatlar,
        })
    }
}

// ── Okuma ───────────────────────────────────────────────────────────────────────────────────────

/// Sekmenin kapsamındaki satırlar ve kapsam dışında kalanların sayıları.
pub struct Kapsam {
    pub satirlar: Vec<Satir>,
    pub ayar: Ayar,
    /// Rolü bilinmeyen (taraf bilgileri / avukat adı eksik) dosyaların borçluları.
    pub rol_bilinmiyor: usize,
    /// Kesinleşmediği kesin bilinen borçlular ([`Bekleme`]): listede görünür, istek atılmaz.
    pub kesinlesmemis: usize,
    /// Kesinleşmesi belirsiz borçlular: listede görünür; iş kesinleşmeyi UYAP'ta denetler.
    pub belirsiz: usize,
    /// Takibi itirazlı / durdurulmuş / elle durumlu borçlular ([`durmus_mu`]): listede görünür, istek atılmaz.
    pub durmus: usize,
    /// Dosyası ya da kendisi pasif / beklemede olan borçlular: listede görünür, istek atılmaz.
    pub pasif: usize,
    /// İpotek / rehin takiplerinin borçluları.
    pub ipotek_rehin: usize,
}

/// Dosya düzeyinde kapsam: "Haciz durumunu UYAP'tan al" işi ve Haciz sekmesi. Kural Sorgu sekmesiyle AYNIDIR
/// ([`neden_bul`]); dosya, en az bir borçlusu kapsamdaysa kapsamdadır (kullanıcı kararı 29.11.2026).
#[derive(Debug, Default)]
pub struct DosyaKapsami {
    /// Kapsamdaki dosyalar, verilen sırayla.
    pub kapsamda: Vec<i64>,
    /// Kapsam dışı dosya sayıları, nedenine göre (dosyanın nedeni: borçlularının nedenlerinden kapsama en yakını).
    pub disi: HashMap<Disi, usize>,
    /// Kapsam dışındaki her dosyanın nedeni.
    pub neden: HashMap<i64, Disi>,
    /// Kesinleşmiş borçlusu bilinmeyen dosyalardan kesinleşmesi UYAP'ta denetlenecek olanlar (verilen sırayla): en az bir
    /// borçlusunun kesinleşmesi belirsiz ([`Karar::denetlenecek`]). İş bu dosyaları da UYAP'tan alır ve kesinleşmeyi orada
    /// denetler; kesinleşmiş çıkan dosyada sürer.
    pub denetlenebilir: Vec<i64>,
}

impl DosyaKapsami {
    pub fn disi_toplam(&self) -> usize {
        self.disi.values().sum()
    }

    /// (takibi kesinleşmemiş, itirazlı / durdurulmuş, diğer: pasif, ipotek / rehin, alacaklı vekili değiliz, tür …)
    pub fn sayilar(&self) -> (usize, usize, usize) {
        let say = |n: Disi| self.disi.get(&n).copied().unwrap_or(0);
        let (k, d) = (say(Disi::Kesinlesmemis), say(Disi::Durmus));
        (k, d, self.disi_toplam() - k - d)
    }

    pub fn json(&self) -> Value {
        let (kesinlesmemis, durmus, diger) = self.sayilar();
        json!({"toplam": self.disi_toplam(), "kesinlesmemis": kesinlesmemis, "durmus": durmus, "diger": diger})
    }

    /// "takibi kesinleşmemiş 12, itirazlı / durdurulmuş 3, diğer 5" (sıfır olanlar yazılmaz).
    pub fn aciklama(&self) -> String {
        self.aciklama_haric(0)
    }

    /// [`aciklama`], ama kesinleşmemişlerden `denetlenecek` tanesi sayılmadan (kesinleşmesi UYAP'ta denetlenecek olanlar).
    pub fn aciklama_haric(&self, denetlenecek: usize) -> String {
        let (k, d, o) = self.sayilar();
        [("takibi kesinleşmemiş", k.saturating_sub(denetlenecek)), ("itirazlı / durdurulmuş", d), ("diğer", o)]
            .iter()
            .filter(|x| x.1 > 0)
            .map(|(ad, n)| format!("{ad} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Verilen dosyaların kapsamı ([`DosyaKapsami`]). Yalnız büro veritabanını okur.
pub fn dosya_kapsami<C: GenericClient>(c: &mut C, dosyalar: &[i64], bugun: NaiveDate) -> Result<DosyaKapsami, String> {
    let idler = dosyalar.to_vec();
    let bizim = crate::icra_dosyalar::bizim_taraflar_sql("d");
    let mut rol: HashMap<i64, &'static str> = HashMap::new();
    for s in c.query(&format!("SELECT d.id, {bizim} FROM dosya d WHERE {UYGUN} AND d.id = ANY($1)"), &[&idler]).map_err(hata)? {
        rol.insert(s.get(0), kayitli_rol(&s.get::<_, Vec<String>>(1)).0);
    }
    // dosya → borçlularının en yakın nedeni (None: kapsamda)
    let mut durum: HashMap<i64, Option<Disi>> = HashMap::new();
    let mut okunmamis: HashSet<i64> = HashSet::new();
    let sql = format!(
        "SELECT d.id, b.ad, COALESCE(i.takibin_yolu_aciklama, ''), COALESCE(i.takibin_sekli_aciklama, ''),
                d.islem_durumu, x.islem_durumu, x.uyap_kesinlesti, x.kesinlesme_durumu, x.uyap_kesinlesme_zamani::date,
                x.kesinlesme_tarihi, x.tebligat_durumu
           FROM dosya_taraf x JOIN dosya d ON d.id = x.dosya_id JOIN birim b ON b.id = d.birim_id
           LEFT JOIN icra_takip_detay i ON i.dosya_id = d.id
          WHERE {UYGUN} AND d.id = ANY($1) AND x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL"
    );
    for s in c.query(&sql, &[&idler]).map_err(hata)? {
        let d: i64 = s.get(0);
        let kb = KesinlesmeBilgisi { uyap: s.get(6), durum: s.get(7), uyap_gunu: s.get(8), tarih: s.get(9), tebligat: s.get(10) };
        let karar = karar_ver(
            rol.get(&d).copied().unwrap_or(""),
            &s.get::<_, String>(1),
            &s.get::<_, String>(2),
            &s.get::<_, String>(3),
            &s.get::<_, String>(4),
            &s.get::<_, String>(5),
            &kb,
            bugun,
        );
        // Kesinleşmesi belirsiz borçlu: dosya "kesinleşmiş" sayılmaz ama denetlenecektir (neden olarak en yakını).
        let n = if karar.denetlenecek { Some(Disi::Kesinlesmemis) } else { karar.engel };
        if karar.denetlenecek {
            okunmamis.insert(d);
        }
        durum
            .entry(d)
            .and_modify(|e| {
                if e.is_some_and(|eski| n.is_none_or(|yeni| yeni.sira() < eski.sira())) {
                    *e = n;
                }
            })
            .or_insert(n);
    }
    let mut out = DosyaKapsami::default();
    for d in dosyalar {
        match durum.get(d).copied().unwrap_or(Some(Disi::Tur)) {
            None => out.kapsamda.push(*d),
            Some(n) => {
                *out.disi.entry(n).or_default() += 1;
                out.neden.insert(*d, n);
                if n == Disi::Kesinlesmemis && okunmamis.contains(d) {
                    out.denetlenebilir.push(*d);
                }
            }
        }
    }
    Ok(out)
}

/// (sorgu kimliği, sayı, ikinci sayı) satırları.
fn sayilar<C: GenericClient>(c: &mut C, sql: &str, idler: &[i64]) -> Result<Vec<(i64, i64, i64)>, String> {
    if idler.is_empty() {
        return Ok(Vec::new());
    }
    Ok(c.query(sql, &[&idler]).map_err(hata)?.iter().map(|r| (r.get(0), r.get(1), r.get(2))).collect())
}

/// SGK alt sorgusunun kısa adı (özet hücresi için).
fn sgk_kisa(alt: &str) -> &'static str {
    match alt {
        "ssk_calisan" => "4/A çalışan",
        "kamu_calisan" => "4/C çalışan",
        "ssk_emekli" => "4/A emekli",
        "kamu_emekli" => "4/C emekli",
        "bagkur_calisan" => "4/B",
        "bagkur_emekli" => "4/B emekli",
        "isyeri" => "işyeri",
        _ => "SGK",
    }
}

pub fn satirlari_oku<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<Kapsam, String> {
    let ayar = ayar_oku(c)?;
    let uygun = UYGUN;
    let mut rol: HashMap<i64, &'static str> = HashMap::new();
    let bizim = crate::icra_dosyalar::bizim_taraflar_sql("d");
    for s in c.query(&format!("SELECT d.id, {bizim} FROM dosya d WHERE {uygun}"), &[]).map_err(hata)? {
        rol.insert(s.get(0), kayitli_rol(&s.get::<_, Vec<String>>(1)).0);
    }
    let alacakli_ad = crate::icra_api::ad_sql("a");
    let borclu_ad = crate::icra_api::ad_sql("t");
    let sql = format!(
        "SELECT x.id, d.id, b.ad, d.dosya_no, d.yil, d.sira_no, d.acilis_tarihi::date, {borclu_ad}, t.tur = 'tuzel',
                ARRAY(SELECT {alacakli_ad} FROM dosya_taraf y JOIN taraf a ON a.id = y.taraf_id
                       WHERE y.dosya_id = d.id AND y.rol = 'alacakli' AND y.uyapta_gorulmedi IS NULL ORDER BY y.sira, y.id),
                COALESCE(i.takibin_yolu_aciklama, ''), COALESCE(i.takibin_sekli_aciklama, ''),
                d.islem_durumu, x.islem_durumu, x.uyap_kesinlesti, x.kesinlesme_durumu, x.uyap_kesinlesme_zamani::date,
                x.kesinlesme_tarihi, x.tebligat_durumu
           FROM dosya_taraf x JOIN dosya d ON d.id = x.dosya_id JOIN birim b ON b.id = d.birim_id JOIN taraf t ON t.id = x.taraf_id
           LEFT JOIN icra_takip_detay i ON i.dosya_id = d.id
          WHERE {uygun} AND x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL"
    );
    let mut out = Kapsam { satirlar: Vec::new(), ayar, rol_bilinmiyor: 0, kesinlesmemis: 0, belirsiz: 0, durmus: 0, pasif: 0, ipotek_rehin: 0 };
    for s in c.query(&sql, &[]).map_err(hata)? {
        let dosya: i64 = s.get(1);
        let birim: String = s.get(2);
        let islem: (String, String) = (s.get(12), s.get(13));
        let kb = KesinlesmeBilgisi { uyap: s.get(14), durum: s.get(15), uyap_gunu: s.get(16), tarih: s.get(17), tebligat: s.get(18) };
        let karar = karar_ver(rol.get(&dosya).copied().unwrap_or(""), &birim, &s.get::<_, String>(10), &s.get::<_, String>(11), &islem.0, &islem.1, &kb, bugun);
        match karar.engel {
            None => out.belirsiz += karar.denetlenecek as usize,
            Some(Disi::RolBilinmiyor) => out.rol_bilinmiyor += 1,
            Some(Disi::IpotekRehin) => out.ipotek_rehin += 1,
            Some(Disi::Pasif) => out.pasif += 1,
            Some(Disi::Durmus) => out.durmus += 1,
            Some(Disi::Kesinlesmemis) => out.kesinlesmemis += 1,
            Some(Disi::AlacakliDegiliz | Disi::Tur) => {}
        }
        // Takibi kesinleşmemiş / durmuş / pasif borçlu listede GÖRÜNÜR (istek atılmaz: `engel`). Rolümüzün bilinmediği ya
        // da alacaklı vekili olmadığımız dosyalar ile ipotek / rehin takipleri bu listede yoktur.
        if matches!(karar.engel, Some(Disi::RolBilinmiyor | Disi::AlacakliDegiliz | Disi::IpotekRehin | Disi::Tur)) {
            continue;
        }
        let uyap = kb.uyap == Some(true);
        out.satirlar.push(Satir {
            bag: s.get(0),
            dosya,
            kume: kume_bul(&birim),
            birim,
            dosya_no: s.get(3),
            yil: s.get(4),
            sira_no: s.get(5),
            acilis: s.get(6),
            borclu: s.get(7),
            kurum: s.get(8),
            alacaklilar: s.get(9),
            uyap,
            engel: karar.engel,
            denetlenecek: karar.denetlenecek,
            bekleme: karar.bekleme,
            kb,
            islem,
            sorgu: HashMap::new(),
            sirada: HashMap::new(),
            hak: None,
            grup: "",
            avukatlar: Vec::new(),
            avukat_ad: String::new(),
        });
    }
    let la = crate::avukat_veri::ListeAvukatlari::oku(c)?;
    for s in &mut out.satirlar {
        s.avukatlar = la.dosyanin(s.dosya);
        s.avukat_ad = la.adlar(&s.avukatlar);
    }

    // Her borçlunun her türdeki SON sorgusu.
    let baglar: Vec<i64> = out.satirlar.iter().map(|s| s.bag).collect();
    struct Son {
        bag: i64,
        tur: &'static str,
        id: i64,
        hucre: Hucre,
    }
    let mut sonlar: Vec<Son> = Vec::new();
    for r in c
        .query(
            "SELECT DISTINCT ON (s.borclu_id, s.sorgu_turu) s.borclu_id, s.sorgu_turu, s.id, s.durum, s.hata_metni,
                    to_char(s.sorgulama_zamani, 'DD.MM.YYYY HH24:MI'), s.sorgulama_zamani::date
               FROM borclu_sorgu s WHERE s.borclu_id = ANY($1) AND s.sorgulama_zamani IS NOT NULL
              ORDER BY s.borclu_id, s.sorgu_turu, s.sorgulama_zamani DESC, s.id DESC",
            &[&baglar],
        )
        .map_err(hata)?
    {
        let tur_s: String = r.get(1);
        let Some(tur) = TURLER.iter().map(|t| t.0).find(|t| *t == tur_s) else { continue };
        let durum = match r.get::<_, String>(3).as_str() {
            "var" => "var",
            "yok" => "yok",
            _ => "engel",
        };
        let gunu: NaiveDate = r.get(6);
        sonlar.push(Son {
            bag: r.get(0),
            tur,
            id: r.get(2),
            hucre: Hucre { id: r.get(2), durum, ozet: String::new(), zaman: r.get(5), gun: (bugun - gunu).num_days().max(0), hata: r.get(4) },
        });
    }

    // Özetler: yalnız "kayıt var" sonuçlarının alt tablolarından, tür başına tek sorgu.
    let idler = |tur: &str| -> Vec<i64> { sonlar.iter().filter(|s| s.tur == tur && s.hucre.durum == "var").map(|s| s.id).collect() };
    let mut ozet: HashMap<i64, String> = HashMap::new();
    for (id, n, _) in sayilar(c, "SELECT sorgu_id, count(*), 0::bigint FROM sorgu_banka WHERE sorgu_id = ANY($1) GROUP BY 1", &idler("banka"))? {
        ozet.insert(id, n.to_string());
    }
    for (id, n, _) in sayilar(c, "SELECT sorgu_id, count(*), 0::bigint FROM sorgu_arac WHERE sorgu_id = ANY($1) GROUP BY 1", &idler("arac"))? {
        ozet.insert(id, n.to_string());
    }
    for (id, n, _) in sayilar(
        c,
        "SELECT t.sorgu_id, count(DISTINCT t.id), count(h.id) FROM sorgu_tasinmaz t
           LEFT JOIN sorgu_tasinmaz_hisse h ON h.tasinmaz_kayit_id = t.id WHERE t.sorgu_id = ANY($1) GROUP BY 1",
        &idler("tapu"),
    )? {
        ozet.insert(id, format!("{n} taşınmaz"));
    }
    for (id, n, _) in sayilar(
        c,
        "SELECT sorgu_id, count(*), count(*) FILTER (WHERE talep_eklenebilir) FROM sorgu_sgk_haciz WHERE sorgu_id = ANY($1) GROUP BY 1",
        &idler("sgk_haciz"),
    )? {
        ozet.insert(id, n.to_string());
    }
    for (id, n, dolu) in sayilar(
        c,
        "SELECT sorgu_id, count(*), count(*) FILTER (WHERE hesap_bakiye IS NOT NULL OR hesap_sube <> '') FROM sorgu_posta_ceki
          WHERE sorgu_id = ANY($1) GROUP BY 1",
        &idler("posta_ceki"),
    )? {
        ozet.insert(id, if dolu == 0 { "var".to_string() } else { format!("{n} hesap") });
    }
    for (id, n, _) in sayilar(
        c,
        "SELECT sorgu_id, count(DISTINCT COALESCE(NULLIF(mersis_no, ''), firma_unvani)), 0::bigint FROM sorgu_firma
          WHERE sorgu_id = ANY($1) GROUP BY 1",
        &idler("firma"),
    )? {
        ozet.insert(id, format!("{n} şirket"));
    }
    for (id, n, _) in sayilar(c, "SELECT sorgu_id, count(*), 0::bigint FROM sorgu_icra_dosyasi WHERE sorgu_id = ANY($1) GROUP BY 1", &idler("icra_dosyasi"))? {
        ozet.insert(id, format!("{n} dosya"));
    }
    let sgk_idler = idler("sgk");
    if !sgk_idler.is_empty() {
        let mut bulunan: HashMap<i64, Vec<&'static str>> = HashMap::new();
        for r in c
            .query("SELECT sorgu_id, alt_tur FROM sorgu_sgk_alt WHERE sorgu_id = ANY($1) AND durum = 'var' ORDER BY id", &[&sgk_idler])
            .map_err(hata)?
        {
            let ad = sgk_kisa(&r.get::<_, String>(1));
            let v = bulunan.entry(r.get(0)).or_default();
            if !v.contains(&ad) {
                v.push(ad);
            }
        }
        for (id, adlar) in bulunan {
            ozet.insert(id, adlar.join(", "));
        }
    }

    let dosyalar: Vec<i64> = out.satirlar.iter().map(|s| s.dosya).collect::<HashSet<_>>().into_iter().collect();
    let hak = bugunku_haklar(c, Some(&dosyalar[..]), bugun)?;
    // Sorgu sırasında bekleyen kalemler.
    let mut sirada: HashMap<i64, HashMap<&'static str, String>> = HashMap::new();
    for r in c.query("SELECT borclu_id, tur, neden FROM sorgu_sirasi WHERE durum = 'bekliyor' AND borclu_id = ANY($1)", &[&baglar]).map_err(hata)? {
        let tur_s: String = r.get(1);
        if let Some(tur) = TURLER.iter().map(|t| t.0).find(|t| *t == tur_s) {
            sirada.entry(r.get(0)).or_default().insert(tur, r.get(2));
        }
    }

    let mut hucreler: HashMap<i64, HashMap<&'static str, Hucre>> = HashMap::new();
    for mut s in sonlar {
        if s.hucre.durum == "var" {
            s.hucre.ozet = ozet.remove(&s.id).unwrap_or_else(|| "var".to_string());
        }
        hucreler.entry(s.bag).or_default().insert(s.tur, s.hucre);
    }
    for s in &mut out.satirlar {
        s.sorgu = hucreler.remove(&s.bag).unwrap_or_default();
        s.sirada = sirada.remove(&s.bag).unwrap_or_default();
        s.hak = hak.get(&s.dosya).copied();
        s.grup = grup_bul(s, &out.ayar);
    }
    Ok(out)
}

/// Dosyaların BUGÜN bilinen kalan ücretsiz hakkı: bugünkü sorguların en düşük "sonra" değeri; sorgu sırası bugün hakkın
/// bittiğini gördüyse 0 (o gün sorgu kaydı oluşmamış olsa da). `dosyalar` verilmezse bütün dosyalar.
pub fn bugunku_haklar<C: GenericClient>(c: &mut C, dosyalar: Option<&[i64]>, bugun: NaiveDate) -> Result<HashMap<i64, i32>, String> {
    let mut hak: HashMap<i64, i32> = HashMap::new();
    for r in c
        .query(
            "SELECT dosya_id, min(kalan_sonra) FROM borclu_sorgu
              WHERE ($1::bigint[] IS NULL OR dosya_id = ANY($1)) AND sorgulama_zamani::date = $2 AND kalan_sonra IS NOT NULL GROUP BY 1
             UNION ALL
             SELECT dosya_id, 0 FROM sorgu_sirasi
              WHERE ($1::bigint[] IS NULL OR dosya_id = ANY($1)) AND durum = 'bekliyor' AND hak_bitti = $2 GROUP BY 1",
            &[&dosyalar, &bugun],
        )
        .map_err(hata)?
    {
        let (d, h): (i64, i32) = (r.get(0), r.get(1));
        hak.entry(d).and_modify(|x| *x = (*x).min(h)).or_insert(h);
    }
    Ok(hak)
}

/// Süzgece uyan satırlar, listede göründükleri sırayla (toplu sorgu planı ve sıraya alma bunu kullanır).
pub fn suzulmus_satirlar<C: GenericClient>(c: &mut C, f: &Filtre, bugun: NaiveDate) -> Result<(Vec<Satir>, Ayar), String> {
    let mut k = satirlari_oku(c, bugun)?;
    k.satirlar = crate::icra_listeler::suz(k.satirlar, c, f.liste, |s| s.dosya)?;
    Ok((suz(k.satirlar, f).0, k.ayar))
}

/// Deneme satırı (öteki modüllerin birim testleri için; özel alanlar burada doldurulur).
#[cfg(test)]
pub(crate) fn bos_satir(bag: i64, dosya: i64) -> Satir {
    Satir {
        bag,
        dosya,
        birim: "X İcra Dairesi".into(),
        dosya_no: format!("2026/{dosya}"),
        yil: 2026,
        sira_no: dosya as i32,
        acilis: None,
        alacaklilar: Vec::new(),
        borclu: format!("B{bag}"),
        kurum: false,
        kume: "genel",
        uyap: true,
        engel: None,
        denetlenecek: false,
        bekleme: None,
        kb: KesinlesmeBilgisi { uyap: Some(true), durum: KesinlesmeDurumu::Kesinlesti.kod().into(), ..Default::default() },
        islem: ("aktif".into(), "aktif".into()),
        sorgu: HashMap::new(),
        sirada: HashMap::new(),
        hak: None,
        grup: "",
        avukatlar: Vec::new(),
        avukat_ad: String::new(),
    }
}

// ── Süzgeç ──────────────────────────────────────────────────────────────────────────────────────

/// Süzgeç sütunları: (anahtar, kodlu = yalnız listeden seçilir, sınırlı seçenek).
const SUTUNLAR: [(&str, bool, bool); 18] = [
    ("avukat", true, false),
    ("birim", false, false),
    ("dosya_no", false, true),
    ("alacakli", false, true),
    ("borclu", false, true),
    ("kume", true, false),
    ("banka", true, false),
    ("arac", true, false),
    ("tapu", true, false),
    ("sgk", true, false),
    ("sgk_haciz", true, false),
    ("posta_ceki", true, false),
    ("firma", true, false),
    ("icra_dosyasi", true, false),
    ("grup", true, false),
    ("yil", true, false),
    ("acilis_yil", true, false),
    ("acilis_ay", true, false),
];

fn sutun_kodlu(k: &str) -> bool {
    SUTUNLAR.iter().any(|s| s.0 == k && s.1)
}

fn etiket(k: &str, d: &str) -> String {
    if tur_mu(k) {
        return hucre_etiketi(d).into();
    }
    match (k, d) {
        ("kume", d) => KUMELER.iter().find(|x| x.0 == d).map(|x| x.1).unwrap_or(d).to_string(),
        ("grup", d) => grup_etiketi(d).into(),
        ("acilis_yil" | "acilis_ay", "") => "(tarihsiz)".into(),
        ("acilis_ay", d) => d.parse::<usize>().ok().and_then(|n| AYLAR.get(n.wrapping_sub(1))).map(|a| a.to_string()).unwrap_or_else(|| d.into()),
        (_, "") => "(boş)".into(),
        (_, d) => d.to_string(),
    }
}

#[derive(Debug, Default, Clone)]
pub struct Filtre {
    pub acilis: (Option<NaiveDate>, Option<NaiveDate>),
    /// Dosya listesi (`icra_listeler`): yalnız bu listedeki dosyaların borçluları; None = hepsi.
    pub liste: Option<i64>,
    pub sutun: HashMap<&'static str, String>,
    /// Süzgeç sırası (Dosya Listesi ile aynı kural: bir süzgecin seçenekleri yalnız kendinden önceki süzgeçlere uyan
    /// satırlardan sayılır).
    pub sira: Vec<&'static str>,
    pub sirala: String,
    pub azalan: bool,
    pub sayfa: usize,
    pub boyut: usize,
}

impl Filtre {
    pub fn oku(q: &HashMap<String, String>) -> Filtre {
        let gun = |a: &str| q.get(a).and_then(|v| crate::icra_veri::tarih::gun_coz(v));
        let mut sutun = HashMap::new();
        for (k, _, _) in SUTUNLAR {
            if let Some(v) = q.get(k).filter(|v| !v.is_empty()) {
                sutun.insert(k, v.clone());
            }
        }
        let mut sira: Vec<&'static str> = Vec::new();
        for a in q.get("sira").map(String::as_str).unwrap_or("").split(',') {
            if let Some((k, _, _)) = SUTUNLAR.iter().find(|s| s.0 == a.trim()) {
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

fn sutun_uyar(k: &str, f: &str, degerler: &[String]) -> bool {
    if f.is_empty() {
        return true;
    }
    let bos = [String::new()];
    let degerler = if degerler.is_empty() { &bos[..] } else { degerler };
    if sutun_kodlu(k) {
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

fn yazi_mi(k: &str, f: &str) -> bool {
    !sutun_kodlu(k) && !f.is_empty() && !f.starts_with('=') && !f.starts_with('!')
}

fn aralikta(g: Option<NaiveDate>, (bas, son): (Option<NaiveDate>, Option<NaiveDate>)) -> bool {
    (bas.is_none() && son.is_none()) || g.is_some_and(|g| bas.is_none_or(|b| g >= b) && son.is_none_or(|s| g <= s))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Anahtar {
    Metin(Vec<(u8, u64)>),
    Sayi(i64, i64),
    Tarih(NaiveDate),
}

fn sirala_anahtari(s: &Satir, alan: &str) -> Option<Anahtar> {
    let metin = |x: &str| (!x.trim().is_empty()).then(|| Anahtar::Metin(tr_sira_anahtari(x.trim())));
    if tur_mu(alan) {
        // Kayıt var olanlar önce; aynı durumdakiler en yeni sorgudan eskiye.
        let kod = hucre_kodu(s, alan);
        let sira = ["var", "yok", "engel", "sorgulanmadi", "yapilmaz"].iter().position(|x| *x == kod).unwrap_or(9) as i64;
        return Some(Anahtar::Sayi(sira, s.sorgu.get(alan).map(|h| h.gun).unwrap_or(0)));
    }
    match alan {
        "birim" => metin(&s.birim),
        "dosya_no" => Some(Anahtar::Sayi(i64::from(s.yil), i64::from(s.sira_no))),
        "alacakli" => metin(&s.alacaklilar.join(", ")),
        "borclu" => metin(&s.borclu),
        "kume" => KUMELER.iter().position(|k| k.0 == s.kume).map(|i| Anahtar::Sayi(i as i64, 0)),
        // Artan = eskiden yeniye (en eski sorgu önce): gün sayısı tersine çevrilir.
        "son" => s.son_gun().map(|g| Anahtar::Sayi(-g, 0)),
        "hak" => s.hak.map(|h| Anahtar::Sayi(i64::from(h), 0)),
        "grup" => GRUPLAR.iter().position(|g| g.0 == s.grup).map(|i| Anahtar::Sayi(i as i64, 0)),
        "acilis" => s.acilis.map(Anahtar::Tarih),
        "avukat" => metin(&s.avukat_ad),
        _ => None,
    }
}

fn siralanir(alan: &str) -> bool {
    tur_mu(alan) || ["birim", "dosya_no", "alacakli", "borclu", "kume", "son", "hak", "grup", "acilis", "avukat"].contains(&alan)
}

/// Seçilen sütuna göre (boşlar sonda); eşitlikte daire, dosya no, borçlu. Varsayılan: daire ve dosya numarası.
fn sirala(satirlar: &mut [Satir], alan: &str, azalan: bool) {
    let (alan, azalan) = if siralanir(alan) { (alan, azalan) } else { ("birim", false) };
    let daire = |a: &Satir, b: &Satir| {
        tr_sira_anahtari(&a.birim)
            .cmp(&tr_sira_anahtari(&b.birim))
            .then((a.yil, a.sira_no).cmp(&(b.yil, b.sira_no)))
            .then(a.bag.cmp(&b.bag))
    };
    satirlar.sort_by(|a, b| {
        match (sirala_anahtari(a, alan), sirala_anahtari(b, alan)) {
            (Some(x), Some(y)) => {
                let o = x.cmp(&y);
                if azalan { o.reverse() } else { o }
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(|| daire(a, b))
    });
}

type Sayim = HashMap<&'static str, HashMap<String, i64>>;

fn suz(satirlar: Vec<Satir>, f: &Filtre) -> (Vec<Satir>, Sayim) {
    let mut sayim: Sayim = HashMap::new();
    let mut gecen = Vec::new();
    for s in satirlar {
        if !aralikta(s.acilis, f.acilis) {
            continue;
        }
        let uyum: Vec<bool> = SUTUNLAR.iter().map(|c| sutun_uyar(c.0, f.deger(c.0), &s.degerler(c.0))).collect();
        for (i, c) in SUTUNLAR.iter().enumerate() {
            let digerleri = uyum.iter().enumerate().all(|(j, u)| j == i || *u || !f.sayimda_uygula(c.0, SUTUNLAR[j].0));
            if digerleri && (!yazi_mi(c.0, f.deger(c.0)) || uyum[i]) {
                let say = sayim.entry(c.0).or_default();
                let tekil: HashSet<String> = s.degerler(c.0).into_iter().collect();
                for d in tekil {
                    *say.entry(d).or_default() += 1;
                }
            }
        }
        if uyum.iter().all(|x| *x) {
            gecen.push(s);
        }
    }
    sirala(&mut gecen, &f.sirala, f.azalan);
    (gecen, sayim)
}

pub fn sorgu_listesi<C: GenericClient>(c: &mut C, f: &Filtre, bugun: NaiveDate) -> Result<Value, String> {
    let mut k = satirlari_oku(c, bugun)?;
    k.satirlar = crate::icra_listeler::suz(k.satirlar, c, f.liste, |s| s.dosya)?;
    let genel_toplam = k.satirlar.len();
    // Alt sekme çubuğu: her türde kaydı bulunan borçlu sayısı (süzgeçlerden bağımsız).
    let sekmeler = crate::icra_sorgu_tur::sekme_sayilari(&k.satirlar);
    let (satirlar, mut sayim) = suz(k.satirlar, f);
    let toplam = satirlar.len();
    let dosya_sayisi = satirlar.iter().map(|s| s.dosya).collect::<HashSet<_>>().len();
    let boyut = f.boyut.clamp(1, 500);
    let sayfa = f.sayfa.max(1);
    let dilim: Vec<Value> = satirlar.iter().skip((sayfa - 1) * boyut).take(boyut).map(|s| s.json(&k.ayar)).collect();
    let sira_bekleyen: i64 = c.query_one("SELECT count(*) FROM sorgu_sirasi WHERE durum = 'bekliyor'", &[]).map_err(hata)?.get(0);
    let mut secenekler = serde_json::Map::new();
    for (a, _, sinirli) in SUTUNLAR {
        let say = sayim.remove(a).unwrap_or_default();
        let liste = secenek_sinirli(say, &|d| etiket(a, d), if sinirli { SECENEK_SINIRI } else { usize::MAX });
        secenekler.insert(a.to_string(), Value::Array(liste));
    }
    let mut yanit = json!({
        "toplam": toplam, "dosya_sayisi": dosya_sayisi, "sayfa": sayfa, "boyut": boyut, "satirlar": dilim, "secenekler": secenekler,
        "secenek_siniri": SECENEK_SINIRI, "genel_toplam": genel_toplam,
        "gruplar": GRUPLAR.iter().map(|(kod, ad)| json!({"kod": kod, "etiket": ad})).collect::<Vec<_>>(),
        "kumeler": KUMELER.iter().map(|(kod, ad)| json!({"kod": kod, "etiket": ad})).collect::<Vec<_>>(),
        "turler": TURLER.iter().map(|(kod, ad)| json!({"kod": kod, "ad": ad, "standart": k.ayar.standart.contains(kod)})).collect::<Vec<_>>(),
        "tazelik_gun": k.ayar.tazelik_gun, "rol_bilinmiyor": k.rol_bilinmiyor,
        "disi": {"kesinlesmemis": k.kesinlesmemis, "belirsiz": k.belirsiz, "durmus": k.durmus, "pasif": k.pasif, "ipotek_rehin": k.ipotek_rehin},
        "bugun": bugun.to_string(), "sira_bekleyen": sira_bekleyen, "oncelik": ONCELIK, "sekmeler": sekmeler,
    });
    crate::avukat_veri::ListeAvukatlari::oku(c)?.yanit_ekle(&mut yanit);
    Ok(yanit)
}

// ── Testler ─────────────────────────────────────────────────────────────────────────────────────

/// Gerçek veritabanı üzerinde senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_kayit as kayit;
    use crate::icra_veri::{dosya_kunyesi_kaydet, YargiTuru};
    let sessiz = |_: &str| {};
    let bugun = chrono::Local::now().date_naive();
    // Dosya + taraflar; alacaklının vekili biziz. Döner: (dosya, borçlu bağları sırayla).
    let dosya = |c: &mut postgres::Client, birim: &str, birim_id: i64, no: &str, borclular: &[(&str, &str)]| -> (i64, Vec<i64>) {
        let rec = json!({"dosyaId": format!("sl-{no}"), "dosyaNo": no, "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
                         "dosyaTur": "İcra Dosyası", "birimAdi": birim, "birimId": birim_id, "dosyaAcilisTarihi": "01.03.2026"});
        let (d, _) = dosya_kunyesi_kaydet(c, &rec, Some(YargiTuru::Icra.kod())).unwrap();
        let mut taraflar = vec![json!({"adi": "LİSTE BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"})];
        taraflar.extend(borclular.iter().map(|(ad, tip)| json!({"adi": ad, "rol": "Borçlu", "kisiKurum": tip})));
        kayit::dosya_taraf_kaydet(c, d, &taraflar, &sessiz).unwrap();
        c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE dosya_id = $1 AND rol = 'alacakli'", &[&d]).unwrap();
        let baglar = c
            .query("SELECT id FROM dosya_taraf WHERE dosya_id = $1 AND rol = 'borclu' ORDER BY sira, id", &[&d])
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        (d, baglar)
    };
    let (d1, b1) = dosya(c, "Sorgu Sekmesi 3. İcra Dairesi", 98101, "2026/701",
                         &[("ALİ TAM", "Kişi"), ("VELİ BEKLEYEN", "Kişi"), ("LİSTE YAPI LTD. ŞTİ.", "Kurum"), ("PASİF KİŞİ", "Kişi")]);
    let (d2, b2) = dosya(c, "Sorgu Sekmesi Abonelik Sözleşmeleri İcra Dairesi", 98102, "2026/702", &[("EKSİK KİŞİ", "Kişi"), ("HİÇ SORGULANMAMIŞ", "Kişi"), ("RET ALAN", "Kişi")]);
    let (d3, b3) = dosya(c, "Sorgu Sekmesi Gayrimenkul Satış İcra Dairesi", 98103, "2026/703", &[("İPOTEK BORÇLUSU", "Kişi")]);
    // Kullanıcı kararları 29.11.2026: istek atılmayan borçlular da GÖRÜNÜR. Dördüncü dosyanın borçluları: UYAP'ta
    // kesinleşmiş ama dosya sonradan durdurulmuş; itiraz edilmiş; UYAP'ta kesinleşmediği BUGÜN okunmuş (programın hesabı
    // "kesinleşti" dese de); UYAP'ta kesinleşmiş ama elle "vefat" işaretli; kesinleşme süresi işleyen; ödeme emri iade dönmüş.
    let (d4, b4) = dosya(c, "Sorgu Sekmesi 5. İcra Dairesi", 98104, "2026/704",
                         &[("DURDURULMUŞ KİŞİ", "Kişi"), ("İTİRAZ EDEN", "Kişi"), ("UYAPTA KESİNLEŞMEMİŞ", "Kişi"), ("VEFAT EDEN", "Kişi"),
                           ("SÜRESİ İŞLEYEN", "Kişi"), ("TEBLİGATI İADE", "Kişi")]);
    let bekliyor = KesinlesmeDurumu::KesinlesmeBekliyor;
    for (bag, uyap, durum, kesinlesebilir, tebligat) in [
        (b4[0], Some(true), KesinlesmeDurumu::DurdurulmusIhtiyatiTedbir, None, ""),
        (b4[1], None, KesinlesmeDurumu::Itiraz, None, ""),
        (b4[2], Some(false), KesinlesmeDurumu::Kesinlesti, None, "teblig_edildi"),
        (b4[3], Some(true), KesinlesmeDurumu::Vefat, None, ""),
        (b4[4], None, bekliyor, Some(bugun + chrono::Duration::days(5)), "teblig_edildi"),
        (b4[5], None, bekliyor, None, "iade"),
    ] {
        c.execute(
            "UPDATE dosya_taraf SET uyap_kesinlesti = $2, uyap_kesinlesme_zamani = CASE WHEN $2::boolean IS NULL THEN NULL ELSE now() END,
                    kesinlesme_durumu = $3, kesinlesme_tarihi = $4, tebligat_durumu = $5 WHERE id = $1",
            &[&bag, &uyap, &durum.kod(), &kesinlesebilir, &tebligat],
        )
        .unwrap();
    }
    // Beşinci dosya: tek borçlusunun kesinleşmesi BELİRSİZ (tebligat kaydı yok, UYAP'tan okunmamış).
    let (d5, b5) = dosya(c, "Sorgu Sekmesi 5. İcra Dairesi", 98104, "2026/705", &[("BELİRSİZ KİŞİ", "Kişi")]);
    let (ali, veli, yapi, pasif) = (b1[0], b1[1], b1[2], b1[3]);
    let (eksik, hic, ret) = (b2[0], b2[1], b2[2]);
    // Kesinleşme: Ali ve şirket UYAP'ta; ikinci dosyadakiler programın hesabıyla; Veli kesinleşmemiş.
    c.execute("UPDATE dosya_taraf SET uyap_kesinlesti = true WHERE id = ANY($1)", &[&vec![ali, yapi, pasif, b3[0]]]).unwrap();
    c.execute("UPDATE dosya_taraf SET kesinlesme_durumu = $2 WHERE id = ANY($1)", &[&vec![eksik, hic, ret], &KesinlesmeDurumu::Kesinlesti.kod()]).unwrap();
    c.execute("UPDATE dosya_taraf SET islem_durumu = 'pasif' WHERE id = $1", &[&pasif]).unwrap();
    assert!(c.query_one("SELECT tur = 'tuzel' FROM taraf t JOIN dosya_taraf x ON x.taraf_id = t.id WHERE x.id = $1", &[&yapi]).unwrap().get::<_, bool>(0));

    // Sorgu kaydı: (borçlu, tür, durum, kaç gün önce, kalan hak sonra) → sorgu kimliği.
    let sorgu = |c: &mut postgres::Client, dosya: i64, bag: i64, tur: &str, durum: &str, gun: i32, sonra: Option<i32>| -> i64 {
        c.query_one(
            "INSERT INTO borclu_sorgu (dosya_id, borclu_id, sorgu_turu, sorgulama_zamani, durum, hata_metni, kalan_sonra)
             VALUES ($1, $2, $3, ($4::date - $5::int)::timestamp + interval '10 hours', $6, $7, $8) RETURNING id",
            &[&dosya, &bag, &tur, &bugun, &gun, &durum, &(if durum == "reddedildi" { "takip kesinleşmemiş" } else { "" }), &sonra],
        )
        .unwrap()
        .get(0)
    };
    // Ali: sekiz tür de taze; banka (2), araç (1), tapu (1 taşınmaz) var. Eski bir banka sorgusu da var: son sorgu geçerlidir.
    sorgu(c, d1, ali, "banka", "yok", 50, None);
    let s_banka = sorgu(c, d1, ali, "banka", "var", 0, Some(3));
    let s_arac = sorgu(c, d1, ali, "arac", "var", 0, Some(4));
    let s_tapu = sorgu(c, d1, ali, "tapu", "var", 2, None);
    let s_sgk = sorgu(c, d1, ali, "sgk", "var", 2, None);
    for tur in ["sgk_haciz", "posta_ceki", "firma", "icra_dosyasi"] {
        sorgu(c, d1, ali, tur, "yok", 2, None);
    }
    c.execute("INSERT INTO sorgu_banka (sorgu_id, sira, banka_adi, eft_kodu) VALUES ($1, 1, 'A BANKASI', 10), ($1, 2, 'B BANKASI', 46)", &[&s_banka]).unwrap();
    c.execute("INSERT INTO sorgu_arac (sorgu_id, sira, plaka) VALUES ($1, 1, '35TST001')", &[&s_arac]).unwrap();
    let tasinmaz: i64 = c.query_one("INSERT INTO sorgu_tasinmaz (sorgu_id, sira, il) VALUES ($1, 1, 'İZMİR') RETURNING id", &[&s_tapu]).unwrap().get(0);
    c.execute("INSERT INTO sorgu_tasinmaz_hisse (tasinmaz_kayit_id, sira, pay, payda) VALUES ($1, 1, '1', '2')", &[&tasinmaz]).unwrap();
    c.execute("INSERT INTO sorgu_sgk_alt (sorgu_id, alt_tur, durum) VALUES ($1, 'ssk_calisan', 'var'), ($1, 'ssk_emekli', 'yok'), ($1, 'isyeri', 'var')", &[&s_sgk]).unwrap();
    // Şirket: Firma yapılmaz; yedi tür dolu ama biri 45 günlük → eskidi.
    for tur in ["banka", "arac", "tapu", "sgk", "sgk_haciz", "posta_ceki"] {
        sorgu(c, d1, yapi, tur, "yok", 5, None);
    }
    sorgu(c, d1, yapi, "icra_dosyasi", "yok", 45, None);
    // Eksik: yalnız banka sorgulanmış. Ret alan: yalnız reddedilmiş sorgu.
    sorgu(c, d2, eksik, "banka", "yok", 1, None);
    sorgu(c, d2, ret, "arac", "reddedildi", 1, None);

    let liste = |c: &mut postgres::Client, q: &[(&str, &str)]| -> Value {
        let mut m: HashMap<String, String> = q.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        m.entry("birim".into()).or_insert_with(|| "Sorgu Sekmesi".into());
        sorgu_listesi(c, &Filtre::oku(&m), bugun).unwrap()
    };
    let v = liste(c, &[]);
    let bul = |v: &Value, bag: i64| v["satirlar"].as_array().unwrap().iter().find(|s| s["bag"] == bag).cloned();
    // Listede HER borçlu görünür (kullanıcı kararları 29.11.2026: veri toplu görünsün): sorgulanabilir beş borçlu (Ali,
    // şirket, eksik, hiç, ret), kesinleşmesi belirsiz iki borçlu (Veli, beşinci dosya), istek atılmayan yedi borçlu
    // (dördüncü dosyanın altı borçlusu ve pasife alınmış borçlu). Yalnız Gayrimenkul Satış dosyası listede yok.
    assert_eq!(v["toplam"], 14, "{v}");
    assert_eq!(v["dosya_sayisi"], 4);
    assert!(bul(&v, b3[0]).is_none());
    assert!(v["disi"]["kesinlesmemis"].as_u64().unwrap() >= 3 && v["disi"]["pasif"].as_u64().unwrap() >= 1 && v["disi"]["ipotek_rehin"].as_u64().unwrap() >= 1);
    assert!(v["disi"]["durmus"].as_u64().unwrap() >= 3 && v["disi"]["belirsiz"].as_u64().unwrap() >= 2, "{}", v["disi"]);
    // (grup, istek engeli, iş kesinleşmeyi UYAP'ta denetleyecek mi)
    let durum = |bag: i64| -> (String, Value, bool) {
        let s = bul(&v, bag).unwrap();
        (s["grup"].as_str().unwrap().to_string(), s["engel"].clone(), s["denetlenecek"].as_bool().unwrap())
    };
    // Belirsiz: istek engeli yok; iş, dosyayı UYAP'tan alırken kesinleşmeyi orada denetler.
    assert_eq!(durum(veli), ("belirsiz".into(), Value::Null, true));
    assert_eq!(durum(b5[0]), ("belirsiz".into(), Value::Null, true));
    // İstek atılmayanlar: görünürler, kendi gruplarındadırlar.
    assert_eq!(durum(b4[0]), ("durmus".into(), json!("durmus"), false));
    assert_eq!(durum(b4[1]), ("durmus".into(), json!("durmus"), false));
    assert_eq!(durum(b4[2]), ("kesinlesmemis".into(), json!("kesinlesmemis"), false), "UYAP'ta kesinleşmediği yeni okunmuş: yeniden sorulmaz");
    assert_eq!(durum(b4[3]), ("durmus".into(), json!("durmus"), false), "elle konan durum (vefat)");
    assert_eq!(durum(b4[4]), ("kesinlesmemis".into(), json!("kesinlesmemis"), false), "süre işliyor");
    assert_eq!(durum(b4[5]), ("kesinlesmemis".into(), json!("kesinlesmemis"), false), "tebligat iade");
    assert_eq!(durum(pasif), ("pasif".into(), json!("pasif"), false), "pasife alınmış borçlu görünür, sorgulanmaz");
    assert_eq!(durum(ali), ("var".into(), Value::Null, false));
    let metin = |bag: i64| bul(&v, bag).unwrap()["kesinlesme_metni"].as_str().unwrap().to_string();
    assert_eq!((metin(b4[0]).as_str(), metin(b4[1]).as_str(), metin(b4[3]).as_str()), ("Durdurulmuş: İhtiyati Tedbir", "İtiraz", "Vefat"));
    assert!(metin(b4[2]).starts_with("UYAP'ta takip kesinleşmemiş (UYAP'tan "), "{}", metin(b4[2]));
    assert!(metin(b4[4]).starts_with("Süre işliyor (kesinleşebileceği gün ") && metin(b4[5]) == "Tebligat sonuçlanmadı (İade)", "{} / {}", metin(b4[4]), metin(b4[5]));
    assert_eq!((metin(veli).as_str(), metin(pasif).as_str()), ("Kesinleşmesi belirsiz: sorguda önce UYAP'ta denetlenir", "Borçlu pasife alınmış"));
    assert!(metin(ali).starts_with("UYAP'ta kesinleşti") && metin(eksik).starts_with("Programın hesabıyla kesinleşti"));
    // Dosya düzeyinde kapsam (haciz işi): en az bir borçlusu kapsamda olan dosya; dışarıdakinin nedeni kapsama en yakını.
    let k = dosya_kapsami(c, &[d1, d4, d3, -1], bugun).unwrap();
    assert_eq!(k.kapsamda, vec![d1]);
    assert_eq!((k.disi.get(&Disi::Kesinlesmemis), k.disi.get(&Disi::IpotekRehin), k.disi.get(&Disi::Tur)), (Some(&1), Some(&1), Some(&1)), "{:?}", k.disi);
    assert_eq!((k.sayilar(), k.aciklama().as_str()), ((1, 0, 2), "takibi kesinleşmemiş 1, diğer 2"));
    assert_eq!(k.json(), json!({"toplam": 3, "kesinlesmemis": 1, "durmus": 0, "diger": 2}));
    // Dördüncü dosyada kesinleşmemiş görünen borçluların hepsinde kesin bir bekleme nedeni var: UYAP'ta denetlenmez.
    assert!(k.denetlenebilir.is_empty(), "{:?}", k.denetlenebilir);
    // Beşinci dosyanın tek borçlusu belirsiz: dosya "kesinleşmiş" sayılmaz ama iş onu UYAP'ta denetler.
    let k5 = dosya_kapsami(c, &[d5, d4], bugun).unwrap();
    assert_eq!((k5.kapsamda.len(), k5.denetlenebilir.as_slice(), k5.disi.get(&Disi::Kesinlesmemis)), (0, &[d5][..], Some(&2)), "{:?}", k5.disi);
    assert_eq!(k5.aciklama_haric(k5.denetlenebilir.len()), "takibi kesinleşmemiş 1");
    let a = bul(&v, ali).unwrap();
    assert_eq!((&a["grup"], &a["kume"], &a["hak"], &a["uyap_kesinlesti"]), (&json!("var"), &json!("genel"), &json!(3), &json!(true)));
    assert_eq!((&a["sorgu"]["banka"]["durum"], &a["sorgu"]["banka"]["ozet"], &a["sorgu"]["banka"]["gun"]), (&json!("var"), &json!("2"), &json!(0)));
    assert_eq!((&a["sorgu"]["arac"]["ozet"], &a["sorgu"]["tapu"]["ozet"], &a["sorgu"]["sgk"]["ozet"]),
               (&json!("1"), &json!("1 taşınmaz"), &json!("4/A çalışan, işyeri")));
    assert_eq!(a["sorgu"]["firma"]["durum"], "yok");
    let y = bul(&v, yapi).unwrap();
    assert_eq!((&y["grup"], &y["kurum"], &y["sorgu"]["firma"]["durum"], &y["sorgu"]["icra_dosyasi"]["eski"]),
               (&json!("eski"), &json!(true), &json!("yapilmaz"), &json!(true)));
    let e = bul(&v, eksik).unwrap();
    assert_eq!((&e["grup"], &e["kume"], &e["hak"], &e["uyap_kesinlesti"]), (&json!("eksik"), &json!("abonelik"), &Value::Null, &json!(false)));
    assert_eq!(bul(&v, hic).unwrap()["grup"], "sorgulanmadi");
    let r = bul(&v, ret).unwrap();
    assert_eq!((&r["grup"], &r["sorgu"]["arac"]["durum"], &r["sorgu"]["arac"]["hata"]), (&json!("engel"), &json!("engel"), &json!("takip kesinleşmemiş")));
    // Adetli seçenekler: gruplar ve kümeler.
    let adet = |v: &Value, sutun: &str, deger: &str| v["secenekler"][sutun].as_array().unwrap().iter().find(|o| o["deger"] == deger).map(|o| o["adet"].as_i64().unwrap()).unwrap_or(0);
    assert_eq!((adet(&v, "grup", "var"), adet(&v, "grup", "eski"), adet(&v, "grup", "eksik"), adet(&v, "grup", "sorgulanmadi"), adet(&v, "grup", "engel")), (1, 1, 1, 1, 1));
    // İstek atılmayanlar ve belirsizler kendi gruplarında: "sorgulanmadı" sayısını şişirmezler.
    assert_eq!((adet(&v, "grup", "belirsiz"), adet(&v, "grup", "kesinlesmemis"), adet(&v, "grup", "durmus"), adet(&v, "grup", "pasif")), (2, 3, 3, 1));
    assert_eq!(liste(c, &[("grup", "kesinlesmemis")])["toplam"], 3);
    assert_eq!(liste(c, &[("grup", "belirsiz\npasif")])["toplam"], 3);
    assert_eq!((adet(&v, "kume", "genel"), adet(&v, "kume", "abonelik"), adet(&v, "banka", "var"), adet(&v, "firma", "yapilmaz")), (11, 3, 1, 1));
    // Süzgeçler ve sıralama.
    assert_eq!(liste(c, &[("kume", "abonelik")])["toplam"], 3);
    assert_eq!(liste(c, &[("banka", "var")])["satirlar"][0]["bag"], ali);
    assert_eq!(liste(c, &[("grup", "eksik\nengel")])["toplam"], 2);
    assert_eq!(liste(c, &[("borclu", "yapı")])["satirlar"][0]["bag"], yapi);
    assert_eq!(liste(c, &[("sirala", "banka")])["satirlar"][0]["bag"], ali, "kayıt var olan önce");
    assert_eq!(liste(c, &[("sirala", "son")])["satirlar"][0]["bag"], yapi, "eskiden yeniye: en eski sorgu önce");
    assert_eq!(liste(c, &[("sirala", "son"), ("yon", "azalan")])["satirlar"][0]["bag"], ali, "yeniden eskiye: bugün sorgulanan önce");
    // Tazelik 60 güne çıkınca şirketin 45 günlük sorgusu eskimiş sayılmaz; standart küme daralınca eksik olan tamamlanır.
    assert!(ayarlar_yaz(c, &json!({"tazelik_gun": 0})).is_err());
    assert!(ayarlar_yaz(c, &json!({"tazelik_gun": 30, "standart": ["olmayan"]})).is_err());
    assert_eq!(ayarlar_yaz(c, &json!({"tazelik_gun": 60})).unwrap()["tazelik_gun"], 60);
    let v = liste(c, &[]);
    assert_eq!((&bul(&v, yapi).unwrap()["grup"], &v["tazelik_gun"]), (&json!("yok"), &json!(60)));
    assert_eq!(ayarlar_yaz(c, &json!({"tazelik_gun": 30, "standart": ["banka"]})).unwrap()["standart"], json!(["banka"]));
    let v = liste(c, &[]);
    assert_eq!((&bul(&v, eksik).unwrap()["grup"], &bul(&v, ret).unwrap()["grup"]), (&json!("yok"), &json!("sorgulanmadi")));
    c.execute("DELETE FROM buro_ayar WHERE anahtar = $1", &[&AYAR]).unwrap();
    assert_eq!(ayarlar(c).unwrap()["tazelik_gun"], TAZELIK_VARSAYILAN);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn satir(kurum: bool, hucreler: &[(&'static str, &'static str, i64)]) -> Satir {
        let mut s = bos_satir(1, 1);
        s.kurum = kurum;
        s.sorgu = hucreler.iter().map(|(t, d, g)| (*t, Hucre { durum: *d, gun: *g, ..Hucre::default() })).collect();
        s
    }

    #[test]
    fn kesinlesme_kurali() {
        use KesinlesmeDurumu as K;
        // UYAP'ta kesinleşmiş; ya da UYAP durumu hiç okunmamış ve programın hesabıyla kesinleşmiş → kapsamda
        assert_eq!(kesinlesme_disi(Some(true), K::Kesinlesti.kod()), None);
        assert_eq!(kesinlesme_disi(Some(true), K::KesinlesmeBekliyor.kod()), None);
        assert_eq!(kesinlesme_disi(Some(true), ""), None);
        assert_eq!(kesinlesme_disi(None, K::Kesinlesti.kod()), None);
        // Kesinleşmemiş: bekliyor, hiç hesaplanamamış, UYAP'ta kesinleşmediği okunmuş (programın hesabı ne derse desin)
        assert_eq!(kesinlesme_disi(None, K::KesinlesmeBekliyor.kod()), Some(Disi::Kesinlesmemis));
        assert_eq!(kesinlesme_disi(None, ""), Some(Disi::Kesinlesmemis));
        assert_eq!(kesinlesme_disi(Some(false), K::Kesinlesti.kod()), Some(Disi::Kesinlesmemis));
        // İtiraz, durdurma ve elle durumlar: UYAP'ta kesinleşmiş olsa da dışarıda. Listeye yeni bir durum eklenirse
        // burada karar verilmeden geçmesin diye bütün durumlar tek tek sınanır.
        for k in K::HEPSI {
            let durmus = !matches!(k, K::Kesinlesti | K::KesinlesmeBekliyor);
            assert_eq!(durmus_mu(k.kod()), durmus, "{}", k.kod());
            if durmus {
                for uyap in [Some(true), Some(false), None] {
                    assert_eq!(kesinlesme_disi(uyap, k.kod()), Some(Disi::Durmus), "{} {uyap:?}", k.kod());
                }
            }
        }
        // Kuralın tamamı: rol → ipotek / rehin → pasif → kesinleşme
        let bugun = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let n = |rol: &str, birim: &str, dosya: &str, borclu: &str, uyap: Option<bool>, kes: &str| {
            karar_ver(rol, birim, "", "", dosya, borclu, &KesinlesmeBilgisi { uyap, durum: kes.into(), ..Default::default() }, bugun)
        };
        let engel = |n: Disi| Karar { engel: Some(n), denetlenecek: false, bekleme: None };
        assert_eq!(n("alacakli", "1. İcra Dairesi", "aktif", "aktif", Some(true), "kesinlesti"), Karar::default());
        assert_eq!(n("", "1. İcra Dairesi", "aktif", "aktif", Some(true), "kesinlesti"), engel(Disi::RolBilinmiyor));
        assert_eq!(n("borclu", "1. İcra Dairesi", "aktif", "aktif", Some(true), "kesinlesti"), engel(Disi::AlacakliDegiliz));
        assert_eq!(n("alacakli", "Gayrimenkul Satış İcra Dairesi", "aktif", "aktif", Some(true), "kesinlesti"), engel(Disi::IpotekRehin));
        assert_eq!(n("alacakli", "1. İcra Dairesi", "aktif", "beklemede", Some(true), "kesinlesti"), engel(Disi::Pasif));
        assert_eq!(n("alacakli", "1. İcra Dairesi", "pasif", "aktif", None, ""), engel(Disi::Pasif), "pasif dosyada kesinleşme denetlenmez");
        assert_eq!(n("alacakli", "1. İcra Dairesi", "aktif", "aktif", Some(true), "durd_iflas"), engel(Disi::Durmus));
        assert_eq!(n("alacakli", "1. İcra Dairesi", "aktif", "aktif", Some(true), "konkordato"), engel(Disi::Durmus), "elle konan durum");
    }

    #[test]
    fn kesinlesme_denetimi() {
        use KesinlesmeDurumu as K;
        let bugun = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let gun = |n: i64| Some(bugun + chrono::Duration::days(n));
        let kb = |uyap: Option<bool>, uyap_gunu: Option<NaiveDate>, durum: &str, tarih: Option<NaiveDate>, tebligat: &str| {
            kesinlesme_karari(&KesinlesmeBilgisi { uyap, uyap_gunu, durum: durum.into(), tarih, tebligat: tebligat.into() }, bugun)
        };
        let tamam = Karar::default();
        let denetle = Karar { engel: None, denetlenecek: true, bekleme: None };
        let bekle = |b: Bekleme| Karar { engel: Some(Disi::Kesinlesmemis), denetlenecek: false, bekleme: Some(b) };
        let bekliyor = K::KesinlesmeBekliyor.kod();
        // Kesinleşmiş: istek atılır, ayrıca denetim gerekmez (sorgu adımı kesinleşmeyi zaten her dosyada okur).
        assert_eq!(kb(Some(true), gun(-30), "kesinlesti", None, "teblig_edildi"), tamam);
        assert_eq!(kb(None, None, "kesinlesti", gun(-5), "teblig_edildi"), tamam);
        // BELİRSİZ → iş, dosyayı UYAP'tan alırken kesinleşmeyi orada denetler (dosya başına 1 istek):
        //   hiç tebligat kaydı yok (eski dosya); tebliğ edilmiş ama günü / mazbatası yok; süre dolmuş ama mazbata dönmemiş;
        //   UYAP'ta kesinleşmediği bir haftadan önce okunmuş.
        assert_eq!(kb(None, None, "", None, ""), denetle);
        assert_eq!(kb(None, None, bekliyor, None, "teblig_edildi"), denetle);
        assert_eq!(kb(None, None, bekliyor, gun(-3), "teblig_edildi"), denetle);
        assert_eq!(kb(None, None, bekliyor, gun(0), "teblig_edildi"), denetle, "kesinleşebileceği gün geldi");
        assert_eq!(kb(Some(false), gun(-YENIDEN_DENETIM_GUN), "kesinlesti", None, "teblig_edildi"), denetle);
        assert_eq!(kb(Some(false), None, bekliyor, None, ""), denetle, "okuma günü bilinmiyorsa eski sayılır");
        // KESİN BİLİNEN → hiç istek atılmaz:
        assert_eq!(kb(None, None, bekliyor, gun(4), "teblig_edildi"), bekle(Bekleme::SureIsliyor));
        for t in ["iade", "dagitimda", "mernis_yok", "yeniden_teblig_talep_edilecek", "yeniden_teblig_talep_edildi"] {
            assert_eq!(kb(None, None, bekliyor, None, t), bekle(Bekleme::Tebligat), "{t}");
            assert_eq!(kb(None, None, "", None, t), bekle(Bekleme::Tebligat), "{t}");
        }
        assert_eq!(kb(Some(false), gun(-(YENIDEN_DENETIM_GUN - 1)), "kesinlesti", None, "teblig_edildi"), bekle(Bekleme::UyaptaGoruldu));
        assert_eq!(kb(Some(false), gun(0), bekliyor, gun(-10), "teblig_edildi"), bekle(Bekleme::UyaptaGoruldu), "bugün okundu: aynı gün yeniden sorulmaz");
        // Durmuş takip: ne istek ne denetim (UYAP'ta kesinleşmiş olsa da).
        assert_eq!(kb(Some(true), gun(-1), "itiraz", None, ""), Karar { engel: Some(Disi::Durmus), denetlenecek: false, bekleme: None });
        // Tebliğ durumlarının hepsi kararda ele alınmış olmalı (listeye yenisi eklenirse burada görülsün).
        for t in crate::icra_veri::TebligatDurumu::HEPSI {
            assert_eq!(TEBLIG_EDILMEMIS.contains(&t.kod()), t.kod() != "teblig_edildi", "{}", t.kod());
        }
    }

    /// Gerçek veride istek kuralının dökümü: büro veritabanı yedeğinin GEÇİCİ KOPYASI üzerinde çalışır; canlıya bağlanmaz
    /// (yöntem: hafıza notu "buro-db-inceleme"; geri yüklemeden sonra `ANALYZE` çalıştırın). Bekleyen şemalar ve rol
    /// işaretleri KOPYAYA uygulanır. Yalnız sayılar yazdırılır (ad, dosya no yok).
    /// `CU_KOPYA_PG="host=127.0.0.1 port=54555 user=postgres dbname=kopya" cargo test --lib icra_sorgu_liste::tests::gercek_kopya_kapsam -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_kopya_kapsam() {
        let url = std::env::var("CU_KOPYA_PG").expect("CU_KOPYA_PG verilmeli");
        assert!(url.contains("dbname=kopya"), "yalnız geçici kopyaya bağlanılır");
        let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
        println!("uygulanan şema sayısı: {}", crate::veritabani::sema_uygula(&mut c).unwrap());
        println!("rol işaretleri ve dosya bağları: {:?}", crate::icra_bag::gerekirse_geri_doldur(&mut c).map(|o| o.map(|x| x.eklenen)));
        let bugun = chrono::Local::now().date_naive();
        let k = satirlari_oku(&mut c, bugun).unwrap();
        let dosya_say = |f: &dyn Fn(&Satir) -> bool| k.satirlar.iter().filter(|s| f(s)).map(|s| s.dosya).collect::<HashSet<_>>().len();
        let say = |f: &dyn Fn(&Satir) -> bool| k.satirlar.iter().filter(|s| f(s)).count();
        println!("Sorgu listesi: {} borçlu, {} dosya görünür | listede olmayan: ipotek / rehin {}, rolü bilinmeyen {}", k.satirlar.len(), dosya_say(&|_| true), k.ipotek_rehin, k.rol_bilinmiyor);
        println!("  sorgulanabilir (kesinleşmiş): {} borçlu, {} dosya", say(&|s| s.engel.is_none() && !s.denetlenecek), dosya_say(&|s| s.engel.is_none() && !s.denetlenecek));
        println!("  kesinleşmesi belirsiz (iş UYAP'ta denetler): {} borçlu, {} dosya", say(&|s| s.denetlenecek), dosya_say(&|s| s.denetlenecek));
        println!("    bunlardan UYAP'ta kesinleşmediği {} günden önce okunmuş: {}", YENIDEN_DENETIM_GUN, say(&|s| s.denetlenecek && s.kb.uyap == Some(false)));
        println!("    programdaki durumu boş (tebligat kaydı yok): {} | kesinleşme bekliyor: {}", say(&|s| s.denetlenecek && s.kb.durum.is_empty()), say(&|s| s.denetlenecek && s.kb.durum == "kesinlesme_bekliyor"));
        for (ad, b) in [("süre işliyor", Bekleme::SureIsliyor), ("tebligat sonuçlanmamış", Bekleme::Tebligat), ("UYAP'ta yakın zamanda kesinleşmediği görülmüş", Bekleme::UyaptaGoruldu)] {
            println!("  istek atılmaz, kesinleşmemiş ({ad}): {} borçlu", say(&|s| s.bekleme == Some(b)));
        }
        println!("  istek atılmaz, itirazlı / durdurulmuş / elle durum: {} borçlu | pasif: {} borçlu", k.durmus, k.pasif);
        let mut gruplar: std::collections::BTreeMap<&str, usize> = Default::default();
        for s in &k.satirlar {
            *gruplar.entry(s.grup).or_default() += 1;
        }
        println!("durum grupları: {gruplar:?}");
        // Dosya düzeyinde (haciz işi): bütün açık icra dosyaları
        let acik: Vec<i64> = c.query("SELECT id FROM dosya WHERE yargi_turu = 2 AND durum_kod = 0", &[]).unwrap().iter().map(|s| s.get(0)).collect();
        let dk = dosya_kapsami(&mut c, &acik, bugun).unwrap();
        let mut nedenler: Vec<(Disi, usize)> = dk.disi.iter().map(|(a, b)| (*a, *b)).collect();
        nedenler.sort_by_key(|x| x.0.sira());
        println!(
            "--- açık icra dosyası {}: kesinleşmiş {} | kesinleşmesi UYAP'ta denetlenecek {} | hiç istek atılmayan {} → {:?} (kesinleşmemiş sayısı denetlenecekleri içerir)",
            acik.len(), dk.kapsamda.len(), dk.denetlenebilir.len(), dk.disi_toplam() - dk.denetlenebilir.len(), nedenler
        );
        // Tasarruf (29.11.2026): kesinleşen borçlu listesi dosyaya her gelişte değil, kesinleşme ve UYAP kimliği kayıtlı
        // değilken okunur. Tam bir tur (bütün türler, hiç sonuç yokmuş gibi): dosyanın günlük ücretsiz hakkı sınırlı
        // olduğu için dosyaya birden çok gün gelinir; eskiden her gelişte liste okunurdu.
        let hazir: i64 = c
            .query_one(&format!("SELECT count(*) FROM dosya_taraf x WHERE {}", crate::borclu_sorgu::kayitli_kimlik_sql("x")), &[])
            .unwrap()
            .get(0);
        println!("--- tasarruf: kesinleşmesi ve UYAP kimliği şu an kayıtlı borçlu: {hazir}");
        let tur_olc = |ad: &str, f: &dyn Fn(&Satir) -> bool| {
            let mut hak: HashMap<i64, i64> = HashMap::new();
            for s in k.satirlar.iter().filter(|s| f(s)) {
                // Toplu sorguda kurum borçluda firma ve icra dosyası sorulmaz; SGK hak harcamaz.
                let n = TURLER
                    .iter()
                    .filter(|(t, _)| crate::icra_sorgu_sira::hak_maliyeti(t) > 0 && !(s.kurum && (*t == "firma" || *t == "icra_dosyasi")))
                    .count() as i64;
                *hak.entry(s.dosya).or_default() += n;
            }
            let dosya = hak.len() as i64;
            let gelis: i64 = hak.values().map(|h| ((h + crate::icra_sorgu_sira::UCRETSIZ_HAK - 1) / crate::icra_sorgu_sira::UCRETSIZ_HAK).max(1)).sum();
            println!("  {ad}: {dosya} dosya, tam turda {gelis} geliş → kesinleşen borçlu listesi eskiden {gelis} kez, şimdi {dosya} kez okunur ({} istek az)", gelis - dosya);
        };
        tur_olc("kesinleşmiş", &|s| s.engel.is_none() && !s.denetlenecek);
        tur_olc("kesinleşmesi belirsiz (hepsi kesinleşmiş çıkarsa; üst sınır)", &|s| s.denetlenecek);
    }

    #[test]
    fn kume_ve_ipotek_rehin() {
        assert_eq!(kume_bul("İzmir Abonelik Sözleşmeleri İcra Dairesi"), "abonelik");
        assert_eq!(kume_bul("İzmir Banka Alacakları İcra Dairesi"), "banka");
        assert_eq!(kume_bul("İzmir 3. İcra Dairesi"), "genel");
        assert!(ipotek_rehin_mi("Adana Gayrimenkul Satış İcra Dairesi", "Genel Haciz Yoluyla Takip", "Örnek 7"));
        assert!(ipotek_rehin_mi("İzmir 3. İcra Dairesi", "Rehnin Paraya Çevrilmesi Yolu İle Takip", ""));
        assert!(ipotek_rehin_mi("İzmir 3. İcra Dairesi", "İpoteğin Paraya Çevrilmesi", "Örnek 6"));
        assert!(ipotek_rehin_mi("İzmir 3. İcra Dairesi", "", "Örnek 9"));
        assert!(ipotek_rehin_mi("İzmir 3. İcra Dairesi", "", " Örnek 8 "));
        // Rehin açığı belgesine dayanan takip genel haciz yoludur.
        assert!(!ipotek_rehin_mi("İzmir 3. İcra Dairesi", "Genel Haciz Yoluyla Takip", "Rehin Açığı Belgesi"));
        assert!(!ipotek_rehin_mi("İzmir 3. İcra Dairesi", "Kambiyo Senetlerine Mahsus Haciz Yolu", "Örnek 10"));
        assert!(!ipotek_rehin_mi("İzmir 3. İcra Dairesi", "Genel Haciz Yoluyla Takip", "Örnek 7"));
    }

    #[test]
    fn gruplar() {
        let a = Ayar { tazelik_gun: 30, standart: vec!["banka", "arac", "firma"] };
        assert_eq!(grup_bul(&satir(false, &[]), &a), "sorgulanmadi");
        assert_eq!(grup_bul(&satir(false, &[("arac", "engel", 1)]), &a), "engel");
        assert_eq!(grup_bul(&satir(false, &[("banka", "yok", 1), ("arac", "engel", 1)]), &a), "eksik");
        assert_eq!(grup_bul(&satir(false, &[("banka", "var", 1), ("arac", "yok", 1)]), &a), "eksik", "firma sorgulanmamış");
        assert_eq!(grup_bul(&satir(true, &[("banka", "var", 1), ("arac", "yok", 1)]), &a), "var", "kurum borçluda firma aranmaz");
        assert_eq!(grup_bul(&satir(false, &[("banka", "yok", 1), ("arac", "yok", 30), ("firma", "yok", 2)]), &a), "yok", "30. gün taze");
        assert_eq!(grup_bul(&satir(false, &[("banka", "var", 1), ("arac", "yok", 31), ("firma", "yok", 2)]), &a), "eski");
        // Standart kümede olmayan türün sonucu grubu etkilemez.
        assert_eq!(grup_bul(&satir(true, &[("banka", "yok", 1), ("arac", "yok", 1), ("tapu", "var", 400)]), &a), "yok");
        // Sırada bekleyen kalemi olan borçlu, öteki durumundan bağımsız "sırada" görünür; hücrede işaret taşır.
        let mut sirali = satir(false, &[("banka", "var", 1), ("arac", "yok", 1), ("firma", "yok", 2)]);
        sirali.sirada.insert("tapu", "hak bitti (28.11.2026)".into());
        assert_eq!(grup_bul(&sirali, &a), "sirada");
        let j = sirali.json(&a);
        assert_eq!((&j["sorgu"]["tapu"]["sirada"], &j["sorgu"]["tapu"]["sira_neden"], &j["sorgu"]["banka"]["sirada"]),
                   (&json!(true), &json!("hak bitti (28.11.2026)"), &Value::Null));
        assert_eq!(hucre_kodu(&satir(true, &[("firma", "var", 1)]), "firma"), "yapilmaz");
        assert_eq!(hucre_kodu(&satir(false, &[]), "tapu"), "sorgulanmadi");
    }

    #[test]
    fn ayar_cozulur() {
        assert_eq!(ayar_coz(&Value::Null), Ayar::default());
        assert_eq!(ayar_coz(&json!({"tazelik_gun": 0, "standart": []})), Ayar::default());
        let a = ayar_coz(&json!({"tazelik_gun": 90, "standart": ["tapu", "banka", "yok"]}));
        assert_eq!((a.tazelik_gun, a.standart), (90, vec!["banka", "tapu"]));
        assert_eq!(ONCELIK.len(), TURLER.len());
        assert!(ONCELIK.iter().all(|k| tur_mu(k)) && TURLER.iter().all(|t| crate::borclu_sorgu::TURLER.contains(&t.0)));
    }

    #[test]
    fn suzgec_ve_siralama() {
        let mut a = satir(false, &[("banka", "var", 3)]);
        a.birim = "İzmir Abonelik Sözleşmeleri İcra Dairesi".into();
        a.kume = kume_bul(&a.birim);
        a.grup = "eksik";
        let mut b = satir(false, &[]);
        b.bag = 2;
        b.sira_no = 2;
        b.grup = "sorgulanmadi";
        let f = |q: &[(&str, &str)]| Filtre::oku(&q.iter().map(|(x, y)| (x.to_string(), y.to_string())).collect::<HashMap<String, String>>());
        let (gecen, sayim) = suz(vec![a.clone(), b.clone()], &f(&[("kume", "abonelik")]));
        assert_eq!((gecen.len(), gecen[0].bag), (1, 1));
        // Küme süzgecinin kendi seçenekleri öteki kümeleri de sayar (süzgeç kendi sütununu daraltmaz).
        assert_eq!((sayim["kume"]["abonelik"], sayim["kume"]["genel"], sayim["grup"].get("sorgulanmadi")), (1, 1, None));
        let (gecen, _) = suz(vec![a.clone(), b.clone()], &f(&[("banka", "!var")]));
        assert_eq!(gecen[0].bag, 2);
        let (gecen, _) = suz(vec![b, a], &f(&[("sirala", "banka")]));
        assert_eq!(gecen[0].bag, 1, "kayıt var olan önce");
        assert_eq!(etiket("banka", "yapilmaz"), "Yapılmaz (kurum borçlu)");
        assert_eq!((etiket("kume", "abonelik"), etiket("grup", "eski")), ("Abonelik".to_string(), "Sorgu eskidi".to_string()));
    }
}
