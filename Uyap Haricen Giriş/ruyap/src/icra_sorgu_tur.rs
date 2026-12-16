//! Sorgu sekmesinin tür başına alt sekmeleri (28.11.2026, kullanıcı isteği; plan `Desktop\süreçler\sorgu haciz satış
//! sekmeleri.md`, "Alt sekmeler").
//!
//! "Tümü" alt sekmesi borçlu başına satırdır (`icra_sorgu_liste`); buradaki listeler tek bir sorgu türünü gösterir ve
//! BULUNAN HER KAYIT bir satırdır: Banka'da her banka, Araç'ta her araç, Tapu'da her hisse, SGK'da her çalışma /
//! emeklilik / Bağ-Kur / işyeri kaydı, SGK Haciz'de her kayıt türü, Posta Çeki'nde her hesap, Firma'da her şirket ve
//! rol, İcra Dosyası'nda borçlunun alacaklı olduğu her dosya. Kaydı olmayan borçlu tek satırdır (kayıt yok /
//! sorgulanmadı / sorgulanamadı). Kapsam "Tümü" ile aynıdır (`icra_sorgu_liste::satirlari_oku`); UYAP'a istek atılmaz.
//!
//! Durum (grup) borçlunun o türdeki SON sorgusuna göredir: var | yok | sorgulanmadi | engel. Tazelik ayrı bir
//! süzgeçtir (`yas`: taze | eski): eskimiş sorgunun bulduğu kayıt listeden düşmez, yalnız işaretlenir. Arayüz
//! açılışta yalnız "kayıt var" satırlarını gösterir.
//!
//! Araç ve tapuda haciz bilgisi sorgu anındaki mahrumiyet / takyidat özetidir (`sorgu_varlik`): haczimizin sırası ya da
//! bugün haciz konursa alınacak sıra (önde: geçerli kamu / icra / ihtiyati hacizler ve rehin / ipotekler).
//!
//! Uç: GET `/__cu__/veri/sorgu_tur_listesi?tur=<tür>&<süzgeçler>&sirala=&yon=&sayfa=&boyut=`

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_api::{haric_listesi, metin_uyar, secenek_sinirli, AYRAC, SECENEK_SINIRI};
use crate::icra_dosyalar::{tr_sira_anahtari, AYLAR};
use crate::icra_sorgu_liste::{Hucre, KUMELER, TURLER};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Durum grupları (kartların sırası).
pub const GRUPLAR: [(&str, &str); 4] = [("var", "Kayıt var"), ("yok", "Kayıt yok"), ("sorgulanmadi", "Sorgulanmadı"), ("engel", "Sorgulanamadı")];

/// Türe özgü sütun.
#[derive(Debug, Clone, Copy)]
pub struct Sutun {
    pub k: &'static str,
    pub ad: &'static str,
    /// Değerleri sınırlı bir kümeden: süzgeç listeden seçilir.
    pub kodlu: bool,
    /// Sayı ya da tarih (sıralama sayısal).
    pub sayi: bool,
    /// Tarih ("eskiden yeniye" sıralanır).
    pub tarih: bool,
    /// Uzun metin (geniş sütun).
    pub genis: bool,
}

const fn yazi(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: false, tarih: false, genis: false }
}
const fn genis(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: false, tarih: false, genis: true }
}
const fn kod(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: true, sayi: false, tarih: false, genis: false }
}
const fn kod_genis(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: true, sayi: false, tarih: false, genis: true }
}
const fn sayi(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: true, tarih: false, genis: false }
}
const fn tarih(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: true, tarih: true, genis: false }
}

/// Türün sütunları. Anahtarlar ortak süzgeç anahtarlarıyla ve sorgu parametreleriyle (tur, sira, sirala, yon, sayfa,
/// boyut, liste) çakışmamalıdır.
pub fn tur_sutunlari(tur: &str) -> Option<&'static [Sutun]> {
    const BANKA: [Sutun; 2] = [genis("banka", "Banka"), kod("uyap", "UYAP Haciz Listesinde")];
    const ARAC: [Sutun; 6] = [
        yazi("plaka", "Plaka"),
        yazi("arac", "Araç"),
        kod("model", "Yıl"),
        kod_genis("haciz", "Üzerindeki Hacizler"),
        kod("yakalama", "Yakalama"),
        sayi("hsira", "Haciz Konursa Sıra"),
    ];
    const TAPU: [Sutun; 6] = [
        genis("tasinmaz", "Taşınmaz"),
        yazi("nitelik", "Nitelik"),
        yazi("pay", "Pay"),
        kod_genis("haciz", "Takyidat"),
        kod("uyari", "Uyarı"),
        sayi("hsira", "Haciz Konursa Sıra"),
    ];
    const SGK: [Sutun; 4] = [kod("kapsam", "Kapsam"), genis("kurum", "İşveren / Kurum"), tarih("baslangic", "Başlangıç"), tarih("bitis", "Çıkış")];
    const SGK_HACIZ: [Sutun; 2] = [genis("kayit", "Kayıt Türü"), kod("talep", "Talebe Eklenebilir")];
    const POSTA: [Sutun; 3] = [yazi("sube", "Şube"), sayi("bakiye", "Bakiye"), genis("hhaciz", "Hesaptaki Haciz")];
    const FIRMA: [Sutun; 4] = [genis("sirket", "Şirket"), kod("rol", "Rol"), kod("sdurum", "Şirket Durumu"), tarih("baslangic", "Başlangıç")];
    const ICRA: [Sutun; 5] =
        [genis("adosya", "Alacaklı Olduğu Dosya"), kod("dtur", "Tür"), kod("ddurum", "Dosya Durumu"), tarih("dacilis", "Açılış"), yazi("yol", "Takip Yolu")];
    Some(match tur {
        "banka" => &BANKA,
        "arac" => &ARAC,
        "tapu" => &TAPU,
        "sgk" => &SGK,
        "sgk_haciz" => &SGK_HACIZ,
        "posta_ceki" => &POSTA,
        "firma" => &FIRMA,
        "icra_dosyasi" => &ICRA,
        _ => return None,
    })
}

/// Ortak süzgeç sütunları: (anahtar, kodlu, sınırlı seçenek).
const ORTAK: [(&str, bool, bool); 11] = [
    ("avukat", true, false),
    ("birim", false, false),
    ("dosya_no", false, true),
    ("alacakli", false, true),
    ("borclu", false, true),
    ("kume", true, false),
    ("grup", true, false),
    ("yas", true, false),
    ("yil", true, false),
    ("acilis_yil", true, false),
    ("acilis_ay", true, false),
];

/// Türe özgü hücre.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Alan {
    /// Hücrede görünen metin (boşsa "—").
    pub metin: String,
    /// Süzgeç değerleri (kodlu sütunda kodlar; boşsa `metin`).
    pub deger: Vec<String>,
    /// Sayısal sıralama anahtarı (sıra, tutar, gün).
    pub sayi: Option<i64>,
    /// İpucu.
    pub ek: String,
}

impl Alan {
    fn metin(m: impl Into<String>) -> Alan {
        Alan { metin: m.into(), ..Alan::default() }
    }
    fn kodlu(m: impl Into<String>, kod: &str) -> Alan {
        Alan { metin: m.into(), deger: vec![kod.to_string()], ..Alan::default() }
    }
    fn tarih(g: Option<NaiveDate>) -> Alan {
        match g {
            Some(g) => Alan { metin: g.format("%d.%m.%Y").to_string(), sayi: Some(i64::from(g.num_days_from_ce())), ..Alan::default() },
            None => Alan::default(),
        }
    }
    fn ek(mut self, e: impl Into<String>) -> Alan {
        self.ek = e.into();
        self
    }
}

#[derive(Debug, Clone)]
pub struct Satir {
    pub bag: i64,
    pub dosya: i64,
    pub birim: String,
    pub dosya_no: String,
    yil: i32,
    sira_no: i32,
    pub acilis: Option<NaiveDate>,
    pub alacaklilar: Vec<String>,
    pub borclu: String,
    pub kume: &'static str,
    /// var | yok | sorgulanmadi | engel
    pub grup: &'static str,
    /// Son sorgunun üstünden geçen gün (sorgu yoksa None).
    pub gun: Option<i64>,
    pub zaman: String,
    pub eski: bool,
    pub hata: String,
    /// Sorgu sırasında bekliyor: bekleme nedeni.
    pub sirada: Option<String>,
    /// Türe özgü hücreler (sütun sırasıyla); kayıtsız satırda boş.
    pub alan: Vec<Alan>,
    /// Borçlunun kayıtları içindeki sırası (aynı borçlunun satırları bu sırayla kalır).
    kayit_sirasi: usize,
    /// Dosyada vekil olan avukatlarımız (çok avukatlı oturum) ve görünen adları.
    pub avukatlar: Vec<i64>,
    pub avukat_ad: String,
}

fn grup_etiketi(kod: &str) -> &'static str {
    GRUPLAR.iter().find(|g| g.0 == kod).map(|g| g.1).unwrap_or("(bilinmiyor)")
}

// ── Biçim (saf) ─────────────────────────────────────────────────────────────────────────────────

/// 1234567.5 → "1.234.567,50"
pub fn para(v: f64) -> String {
    let kurus = (v.abs() * 100.0).round() as i64;
    let (tam, kesir) = (kurus / 100, kurus % 100);
    let s = tam.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    format!("{}{out},{kesir:02}", if v < 0.0 { "-" } else { "" })
}

/// Tapu payı: "371,000" → "371"; pay ile payda eşitse "tam".
pub fn pay_yaz(pay: &str, payda: &str) -> String {
    let sade = |x: &str| -> String {
        let x = x.trim();
        match x.replace(',', ".").parse::<f64>() {
            Ok(v) if v.fract() == 0.0 => format!("{}", v as i64),
            _ => x.to_string(),
        }
    };
    let (p, d) = (sade(pay), sade(payda));
    if p.is_empty() && d.is_empty() {
        String::new()
    } else if p == d {
        "tam".into()
    } else {
        format!("{p}/{d}")
    }
}

/// Araç / hisse üzerindeki hacizlerin özeti.
#[derive(Debug, Clone, Default)]
pub struct Yuk {
    pub bizim_tarih: Option<String>,
    pub bizim_dustu: bool,
    /// Haczimizin sırası (geçerli haczimiz varsa).
    pub sira: Option<i32>,
    pub kamu: i32,
    pub kamu_aday: i32,
    /// Rehin (araç) / ipotek (taşınmaz).
    pub rehin: i32,
    pub icra_gecerli: i32,
    pub icra_dusmus: i32,
    pub ihtiyati: i32,
    pub tedbir: bool,
    pub ayrinti_hatasi: String,
}

/// (özet metni, süzgeç kodu: bizim | dusmus | yuklu | temiz | bilinmiyor, bugün haciz konursa alınacak sıra).
/// Geçerli haczimiz varsa "konursa sıra" yoktur. Kamu haczi adayları icra hacizleri içinde sayılıdır.
pub fn yuk_ozeti(y: &Yuk, rehin_adi: &str) -> (String, &'static str, Option<i64>) {
    if !y.ayrinti_hatasi.trim().is_empty() {
        return ("ayrıntı alınamadı".into(), "bilinmiyor", None);
    }
    let mut p: Vec<String> = Vec::new();
    let tarih = y.bizim_tarih.as_deref().map(|t| format!(" ({t})")).unwrap_or_default();
    if let Some(n) = y.sira {
        p.push(format!("haczimiz {n}. sırada{tarih}"));
    } else if y.bizim_dustu {
        p.push(format!("haczimiz düşmüş{tarih}"));
    }
    if y.rehin > 0 {
        p.push(format!("{} {rehin_adi}", y.rehin));
    }
    if y.kamu > 0 {
        p.push(format!("{} kamu haczi", y.kamu));
    }
    if y.icra_gecerli > 0 || y.icra_dusmus > 0 {
        let dusmus = if y.icra_dusmus > 0 { format!(" ({} düşmüş)", y.icra_dusmus) } else { String::new() };
        p.push(format!("{} geçerli icra haczi{dusmus}", y.icra_gecerli));
    }
    if y.kamu_aday > 0 {
        p.push(format!("{} kamu haczi olabilir", y.kamu_aday));
    }
    if y.ihtiyati > 0 {
        p.push(format!("{} ihtiyati haciz", y.ihtiyati));
    }
    if y.tedbir {
        p.push("tedbir".into());
    }
    let onde = i64::from(y.kamu + y.rehin + y.icra_gecerli + y.ihtiyati);
    let kod = if y.sira.is_some() {
        "bizim"
    } else if y.bizim_dustu {
        "dusmus"
    } else if onde > 0 {
        "yuklu"
    } else {
        "temiz"
    };
    let metin = if p.is_empty() { "hacizsiz".to_string() } else { p.join(" · ") };
    (metin, kod, if y.sira.is_some() { None } else { Some(onde + 1) })
}

fn sira_alani(konursa: Option<i64>, bizim: Option<i32>) -> Alan {
    match (konursa, bizim) {
        (Some(n), _) => Alan { metin: format!("{n}."), sayi: Some(n), ..Alan::default() },
        (None, Some(n)) => Alan { ek: format!("Haczimiz var: {n}. sırada"), ..Alan::default() },
        _ => Alan::default(),
    }
}

/// Kodlu sütun değerinin süzgeç etiketi.
fn alan_etiketi(tur: &str, k: &str, d: &str) -> String {
    match (tur, k, d) {
        (_, _, "") => "(boş)".into(),
        (_, "haciz", "bizim") => "Haczimiz var".into(),
        (_, "haciz", "dusmus") => "Haczimiz düşmüş".into(),
        (_, "haciz", "yuklu") => "Başka haciz / rehin var".into(),
        (_, "haciz", "temiz") => "Hacizsiz".into(),
        (_, "haciz", "bilinmiyor") => "Ayrıntı alınamadı".into(),
        (_, "yakalama", "var") | (_, "talep", "evet") => if k == "talep" { "Evet" } else { "Var" }.into(),
        (_, "yakalama", "yok") | (_, "talep", "hayir") => if k == "talep" { "Hayır" } else { "Yok" }.into(),
        ("banka", "uyap", "var") => "Var".into(),
        ("banka", "uyap", "yok") => "Listede yok".into(),
        ("banka", "uyap", "onay") => "Onay bekliyor".into(),
        ("banka", "uyap", "bilinmiyor") => "Bilinmiyor".into(),
        (_, _, d) => d.to_string(),
    }
}

// ── Kayıtlar (tür tür, topluca) ─────────────────────────────────────────────────────────────────

type Kayitlar = HashMap<i64, Vec<Vec<Alan>>>;

fn ekle(k: &mut Kayitlar, sorgu: i64, alanlar: Vec<Alan>) {
    k.entry(sorgu).or_default().push(alanlar);
}

/// Türün "kayıt var" sorgularının kayıtları: sorgu kimliği → satırlar (her biri sütun sırasıyla hücreler).
fn kayitlari_oku<C: GenericClient>(c: &mut C, tur: &str, idler: &[i64]) -> Result<Kayitlar, String> {
    let mut k: Kayitlar = HashMap::new();
    if idler.is_empty() {
        return Ok(k);
    }
    let bos = |x: String, yerine: &str| if x.trim().is_empty() { yerine.to_string() } else { x };
    match tur {
        "banka" => {
            for r in c
                .query(
                    "SELECT b.sorgu_id, b.banka_adi, r.durum, r.uyap_banka_id IS NOT NULL, COALESCE(u.ad, ''), b.eft_kodu
                       FROM sorgu_banka b LEFT JOIN banka_rehberi r ON r.eft_kodu = b.eft_kodu LEFT JOIN uyap_banka u ON u.id = r.uyap_banka_id
                      WHERE b.sorgu_id = ANY($1) ORDER BY b.sorgu_id, b.sira, b.id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let (durum, esli): (Option<String>, Option<bool>) = (r.get(2), r.get(3));
                let kod = match (durum.as_deref(), esli.unwrap_or(false)) {
                    (Some("onaylandi"), true) => "var",
                    (Some("onaylandi"), false) | (Some("listede_yok"), _) => "yok",
                    (Some(_), _) => "onay",
                    (None, _) => "bilinmiyor",
                };
                let uyap_adi: String = r.get(4);
                let ek = match kod {
                    "var" => format!("UYAP haciz listesinde: {uyap_adi}"),
                    "yok" => "UYAP'ın banka haczi listesinde yok: bu bankaya UYAP üzerinden haciz gönderilemez".into(),
                    "onay" => "Eşleşme onayınızı bekliyor (Ayarlar → Haciz talepleri)".into(),
                    _ => "UYAP haciz listesindeki karşılığı henüz belli değil".into(),
                };
                let eft = r.get::<_, Option<i32>>(5).map(|e| format!("EFT kodu: {e}")).unwrap_or_default();
                ekle(&mut k, r.get(0), vec![Alan::metin(r.get::<_, String>(1)).ek(eft), Alan::kodlu(alan_etiketi(tur, "uyap", kod), kod).ek(ek)]);
            }
        }
        "arac" => {
            for r in c
                .query(
                    "SELECT a.sorgu_id, a.plaka, a.plaka_maskeli, a.marka, a.ticari_ad, a.model_yili, a.cins, a.renk,
                            to_char(a.bizim_haciz_tarihi, 'DD.MM.YYYY'), a.bizim_haciz_dustu, a.haciz_sirasi, a.kamu_haciz_sayisi, a.rehin_sayisi,
                            a.yakalama_var, a.gecerli_icra_haciz_sayisi, a.dusmus_icra_haciz_sayisi, a.ihtiyati_haciz_sayisi, a.tedbir_sayisi,
                            a.ayrinti_hatasi, (SELECT count(*) FROM sorgu_arac_otopark o WHERE o.arac_id = a.id)
                       FROM sorgu_arac a WHERE a.sorgu_id = ANY($1) ORDER BY a.sorgu_id, a.sira, a.id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let (acik, maskeli): (String, String) = (r.get(1), r.get(2));
                let plaka = if acik.trim().is_empty() { maskeli } else { acik };
                let arac = [r.get::<_, String>(3), r.get::<_, String>(4)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
                let cins_renk = [r.get::<_, String>(6), r.get::<_, String>(7)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                let y = Yuk {
                    bizim_tarih: r.get(8),
                    bizim_dustu: r.get(9),
                    sira: r.get(10),
                    kamu: r.get(11),
                    rehin: r.get(12),
                    icra_gecerli: r.get(14),
                    icra_dusmus: r.get(15),
                    ihtiyati: r.get(16),
                    tedbir: r.get::<_, i32>(17) > 0,
                    ayrinti_hatasi: r.get(18),
                    ..Yuk::default()
                };
                let (metin, kod, konursa) = yuk_ozeti(&y, "rehin");
                let (yakalama, otopark): (bool, i64) = (r.get(13), r.get(19));
                let yakalama_metni = match (yakalama, otopark > 0) {
                    (_, true) => "Var · otoparkta",
                    (true, false) => "Var",
                    _ => "Yok",
                };
                ekle(
                    &mut k,
                    r.get(0),
                    vec![
                        Alan::metin(plaka),
                        Alan::metin(arac).ek(cins_renk),
                        Alan::metin(r.get::<_, String>(5)),
                        Alan::kodlu(metin, kod),
                        Alan::kodlu(yakalama_metni, if yakalama || otopark > 0 { "var" } else { "yok" }),
                        sira_alani(konursa, y.sira),
                    ],
                );
            }
        }
        "tapu" => {
            for r in c
                .query(
                    "SELECT t.sorgu_id, t.il, t.ilce, t.mahalle, t.ada, t.parsel, t.nitelik, t.ayrinti_hatasi, h.id, h.pay, h.payda, h.elbirligi,
                            to_char(h.bizim_haciz_tarihi, 'DD.MM.YYYY'), h.bizim_haciz_dustu, h.haciz_sirasi, h.kamu_haciz_sayisi, h.kamu_aday_sayisi,
                            h.gecerli_icra_haciz_sayisi, h.dusmus_icra_haciz_sayisi, h.ihtiyati_haciz_sayisi, h.ipotek_sayisi, h.tedbir_var,
                            h.kamulastirma_var, h.ayrinti_hatasi, t.mevkii
                       FROM sorgu_tasinmaz t LEFT JOIN sorgu_tasinmaz_hisse h ON h.tasinmaz_kayit_id = t.id
                      WHERE t.sorgu_id = ANY($1) ORDER BY t.sorgu_id, t.sira, t.id, h.sira, h.id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let yer = [r.get::<_, String>(1), r.get::<_, String>(2), r.get::<_, String>(3)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
                let (ada, parsel): (String, String) = (r.get(4), r.get(5));
                let tasinmaz = if ada.trim().is_empty() && parsel.trim().is_empty() { yer } else { format!("{yer} · {}/{}", ada.trim(), parsel.trim()) };
                let mevkii: String = r.get(24);
                let tasinmaz = Alan::metin(tasinmaz).ek(if mevkii.trim().is_empty() { String::new() } else { format!("Mevkii: {}", mevkii.trim()) });
                let nitelik = Alan::metin(r.get::<_, String>(6));
                if r.get::<_, Option<i64>>(8).is_none() {
                    // Hisse bilgisi alınamamış taşınmaz.
                    let neden = bos(r.get::<_, String>(7), "hisse bilgisi yok");
                    ekle(&mut k, r.get(0), vec![tasinmaz, nitelik, Alan::default(), Alan::kodlu("ayrıntı alınamadı", "bilinmiyor").ek(neden), Alan::default(), Alan::default()]);
                    continue;
                }
                let y = Yuk {
                    bizim_tarih: r.get(12),
                    bizim_dustu: r.get::<_, Option<bool>>(13).unwrap_or(false),
                    sira: r.get(14),
                    kamu: r.get::<_, Option<i32>>(15).unwrap_or(0),
                    kamu_aday: r.get::<_, Option<i32>>(16).unwrap_or(0),
                    icra_gecerli: r.get::<_, Option<i32>>(17).unwrap_or(0),
                    icra_dusmus: r.get::<_, Option<i32>>(18).unwrap_or(0),
                    ihtiyati: r.get::<_, Option<i32>>(19).unwrap_or(0),
                    rehin: r.get::<_, Option<i32>>(20).unwrap_or(0),
                    tedbir: r.get::<_, Option<bool>>(21).unwrap_or(false),
                    ayrinti_hatasi: r.get::<_, Option<String>>(23).unwrap_or_default(),
                };
                let (metin, kod, konursa) = yuk_ozeti(&y, "ipotek");
                let mut uyarilar: Vec<&str> = Vec::new();
                if r.get::<_, Option<bool>>(11).unwrap_or(false) {
                    uyarilar.push("elbirliği");
                }
                if y.tedbir {
                    uyarilar.push("tedbir");
                }
                if r.get::<_, Option<bool>>(22).unwrap_or(false) {
                    uyarilar.push("kamulaştırma");
                }
                if y.kamu_aday > 0 {
                    uyarilar.push("kamu haczi olabilir");
                }
                let uyari = Alan { metin: uyarilar.join(", "), deger: if uyarilar.is_empty() { vec![String::new()] } else { uyarilar.iter().map(|x| x.to_string()).collect() }, ..Alan::default() };
                let pay = pay_yaz(&r.get::<_, Option<String>>(9).unwrap_or_default(), &r.get::<_, Option<String>>(10).unwrap_or_default());
                ekle(&mut k, r.get(0), vec![tasinmaz, nitelik, Alan::metin(pay), Alan::kodlu(metin, kod), uyari, sira_alani(konursa, y.sira)]);
            }
        }
        "sgk" => {
            let kapsam = |alt: &str| match alt {
                "ssk_calisan" => "4/A çalışan",
                "kamu_calisan" => "4/C çalışan",
                "ssk_emekli" => "4/A emekli",
                "kamu_emekli" => "4/C emekli",
                "bagkur_emekli" => "4/B emekli",
                "bagkur_calisan" => "4/B (Bağ-Kur)",
                "isyeri" => "İşyeri (işveren)",
                _ => "SGK",
            };
            for r in c
                .query(
                    "SELECT a.sorgu_id, a.alt_tur, COALESCE(NULLIF(c.isyeri_unvan, ''), c.kurum), COALESCE(c.son_ise_giris, c.ilk_ise_giris), c.isten_cikis,
                            c.unvan, c.kurum_il, c.durum_aciklamasi
                       FROM sorgu_sgk_calisma c JOIN sorgu_sgk_alt a ON a.id = c.alt_id WHERE a.sorgu_id = ANY($1) ORDER BY a.sorgu_id, a.id, c.id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let ek = [r.get::<_, String>(5), r.get::<_, String>(6), r.get::<_, String>(7)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                let ad = kapsam(&r.get::<_, String>(1));
                ekle(&mut k, r.get(0), vec![Alan::kodlu(ad, ad), Alan::metin(r.get::<_, String>(2)).ek(ek), Alan::tarih(r.get(3)), Alan::tarih(r.get(4))]);
            }
            for r in c
                .query(
                    "SELECT a.sorgu_id, a.alt_tur, e.banka, e.sube, e.aylik_baslangic, e.aylik::float8, e.aylik_durumu, e.aylik_turu
                       FROM sorgu_sgk_emeklilik e JOIN sorgu_sgk_alt a ON a.id = e.alt_id WHERE a.sorgu_id = ANY($1) ORDER BY a.sorgu_id, a.id, e.id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let banka = [r.get::<_, String>(2), r.get::<_, String>(3)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                let mut ek: Vec<String> = [r.get::<_, String>(7), r.get::<_, String>(6)].into_iter().filter(|x| !x.trim().is_empty()).collect();
                if let Some(a) = r.get::<_, Option<f64>>(5) {
                    ek.push(format!("aylık {} TL", para(a)));
                }
                let ad = kapsam(&r.get::<_, String>(1));
                ekle(&mut k, r.get(0), vec![Alan::kodlu(ad, ad), Alan::metin(bos(banka, "(aylık bankası belirtilmemiş)")).ek(ek.join(" · ")), Alan::tarih(r.get(4)), Alan::default()]);
            }
            for r in c
                .query(
                    "SELECT a.sorgu_id, b.tescil_tarihi, b.terk_tarihi, b.terk_aciklama, b.meslek_il, b.meslek_ilce
                       FROM sorgu_sgk_bagkur b JOIN sorgu_sgk_alt a ON a.id = b.alt_id WHERE a.sorgu_id = ANY($1) ORDER BY a.sorgu_id, a.id, b.id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let yer = [r.get::<_, String>(4), r.get::<_, String>(5)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
                let ad = kapsam("bagkur_calisan");
                ekle(&mut k, r.get(0), vec![Alan::kodlu(ad, ad), Alan::metin(bos(yer, "Bağ-Kur tescili")).ek(r.get::<_, String>(3)), Alan::tarih(r.get(1)), Alan::tarih(r.get(2))]);
            }
            for r in c
                .query(
                    "SELECT a.sorgu_id, i.unvan, i.il, i.mahiyet, i.adres
                       FROM sorgu_sgk_isyeri i JOIN sorgu_sgk_alt a ON a.id = i.alt_id WHERE a.sorgu_id = ANY($1) ORDER BY a.sorgu_id, a.id, i.id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let ek = [r.get::<_, String>(3), r.get::<_, String>(4)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                let ad = kapsam("isyeri");
                ekle(&mut k, r.get(0), vec![Alan::kodlu(ad, ad), Alan::metin(r.get::<_, String>(1)).ek(ek), Alan::default(), Alan::default()]);
            }
        }
        "sgk_haciz" => {
            for r in c
                .query("SELECT sorgu_id, kayit_turu, talep_eklenebilir FROM sorgu_sgk_haciz WHERE sorgu_id = ANY($1) ORDER BY sorgu_id, sira, id", &[&idler])
                .map_err(hata)?
            {
                let kod = if r.get::<_, bool>(2) { "evet" } else { "hayir" };
                ekle(&mut k, r.get(0), vec![Alan::metin(r.get::<_, String>(1)), Alan::kodlu(alan_etiketi(tur, "talep", kod), kod)]);
            }
        }
        "posta_ceki" => {
            for r in c
                .query(
                    "SELECT sorgu_id, hesap_sube, hesap_bakiye::float8, haciz_koyan, haciz_tarihi, haciz_tutar::float8
                       FROM sorgu_posta_ceki WHERE sorgu_id = ANY($1) ORDER BY sorgu_id, sira, id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let bakiye = match r.get::<_, Option<f64>>(2) {
                    Some(b) => Alan { metin: format!("{} TL", para(b)), sayi: Some((b * 100.0).round() as i64), ..Alan::default() },
                    None => Alan::default(),
                };
                let koyan: String = r.get(3);
                let haciz = if koyan.trim().is_empty() {
                    "yok".to_string()
                } else {
                    let mut p = vec![koyan.trim().to_string()];
                    if let Some(g) = r.get::<_, Option<NaiveDate>>(4) {
                        p.push(g.format("%d.%m.%Y").to_string());
                    }
                    if let Some(t) = r.get::<_, Option<f64>>(5) {
                        p.push(format!("{} TL", para(t)));
                    }
                    p.join(" · ")
                };
                ekle(&mut k, r.get(0), vec![Alan::metin(bos(r.get(1), "(şube bilgisi yok)")), bakiye, Alan::metin(haciz)]);
            }
        }
        "firma" => {
            for r in c
                .query(
                    "SELECT sorgu_id, firma_unvani, tur, ortaklik_turu, aktif_pasif, tescil_durumu, baslangic, yetki_suresi, mersis_no
                       FROM sorgu_firma WHERE sorgu_id = ANY($1) ORDER BY sorgu_id, sira, id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let rol = match crate::icra_tebligat::tr_kucuk(&r.get::<_, String>(2)).as_str() {
                    "ortak" => "Ortak",
                    "temsilci" => "Temsilci",
                    _ => "Diğer",
                };
                let ek = [r.get::<_, String>(3), r.get::<_, String>(7)].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                let durum = bos(r.get(4), "(belirtilmemiş)");
                let mersis: String = r.get(8);
                ekle(
                    &mut k,
                    r.get(0),
                    vec![
                        Alan::metin(r.get::<_, String>(1)).ek(if mersis.trim().is_empty() { String::new() } else { format!("MERSİS: {}", mersis.trim()) }),
                        Alan::kodlu(rol, rol).ek(ek),
                        Alan::kodlu(durum.clone(), &durum).ek(r.get::<_, String>(5)),
                        Alan::tarih(r.get(6)),
                    ],
                );
            }
        }
        "icra_dosyasi" => {
            for r in c
                .query(
                    "SELECT sorgu_id, birim_adi, dosya_no, dosya_tur, durum, acilis::date, takip_yolu, takip_turu, takip_sekli
                       FROM sorgu_icra_dosyasi WHERE sorgu_id = ANY($1) ORDER BY sorgu_id, sira, id",
                    &[&idler],
                )
                .map_err(hata)?
            {
                let (yol, turu): (String, String) = (r.get(6), r.get(7));
                let dtur = bos(r.get(3), "(belirtilmemiş)");
                let ddurum = bos(r.get(4), "(belirtilmemiş)");
                ekle(
                    &mut k,
                    r.get(0),
                    vec![
                        Alan::metin(format!("{} {}", r.get::<_, String>(1).trim(), r.get::<_, String>(2).trim())),
                        Alan::kodlu(dtur.clone(), &dtur),
                        Alan::kodlu(ddurum.clone(), &ddurum),
                        Alan::tarih(r.get(5)),
                        Alan::metin(if yol.trim().is_empty() { turu } else { yol }).ek(r.get::<_, String>(8)),
                    ],
                );
            }
        }
        _ => {}
    }
    Ok(k)
}

// ── Satırlar ────────────────────────────────────────────────────────────────────────────────────

/// Kapsamdaki borçlulardan türün satırları: kaydı olan borçluda kayıt başına, olmayanda tek satır.
fn satirlari_kur(kapsam: Vec<crate::icra_sorgu_liste::Satir>, tur: &'static str, mut kayitlar: Kayitlar, sutun: usize, tazelik: i64) -> Vec<Satir> {
    let mut out = Vec::new();
    for s in kapsam {
        if tur == "firma" && s.kurum {
            continue;
        }
        let h: Option<&Hucre> = s.sorgu.get(tur);
        let (grup, gun, zaman, eski, hata_metni) = match h {
            None => ("sorgulanmadi", None, String::new(), false, String::new()),
            Some(h) if h.durum == "engel" => ("engel", Some(h.gun), h.zaman.clone(), false, h.hata.clone()),
            Some(h) => (if h.durum == "var" { "var" } else { "yok" }, Some(h.gun), h.zaman.clone(), h.gun > tazelik, String::new()),
        };
        let satirlar: Vec<Vec<Alan>> = match h.filter(|h| h.durum == "var") {
            Some(h) => kayitlar.remove(&h.id).filter(|k| !k.is_empty()).unwrap_or_else(|| {
                // Kayıt var ama satırları ayrıştırılamamış: özetle tek satır (ayrıntısı dosya kartında).
                let mut a = vec![Alan::default(); sutun];
                a[0] = Alan::metin(if h.ozet.is_empty() { "kayıt var".to_string() } else { h.ozet.clone() }).ek("Ayrıntısı dosya kartında (Borçlular)");
                vec![a]
            }),
            None => vec![Vec::new()],
        };
        for (i, alan) in satirlar.into_iter().enumerate() {
            out.push(Satir {
                bag: s.bag,
                dosya: s.dosya,
                birim: s.birim.clone(),
                dosya_no: s.dosya_no.clone(),
                yil: s.yil,
                sira_no: s.sira_no,
                acilis: s.acilis,
                alacaklilar: s.alacaklilar.clone(),
                borclu: s.borclu.clone(),
                kume: s.kume,
                grup,
                gun,
                zaman: zaman.clone(),
                eski,
                hata: hata_metni.clone(),
                sirada: s.sirada.get(tur).cloned(),
                alan,
                kayit_sirasi: i,
                avukatlar: s.avukatlar.clone(),
                avukat_ad: s.avukat_ad.clone(),
            });
        }
    }
    out
}

impl Satir {
    fn degerler(&self, k: &str, sutunlar: &[Sutun]) -> Vec<String> {
        let bir = |x: &str| vec![x.to_string()];
        match k {
            "birim" => bir(&self.birim),
            "dosya_no" => bir(&self.dosya_no),
            "alacakli" => self.alacaklilar.clone(),
            "borclu" => bir(&self.borclu),
            "kume" => bir(self.kume),
            "grup" => bir(self.grup),
            "avukat" => crate::avukat_veri::avukat_degerleri(&self.avukatlar),
            "yas" => bir(match (self.grup, self.eski) {
                ("var" | "yok", true) => "eski",
                ("var" | "yok", false) => "taze",
                _ => "",
            }),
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

    fn json(&self) -> Value {
        json!({
            "bag": self.bag, "dosya": self.dosya, "birim": self.birim, "dosya_no": self.dosya_no, "alacaklilar": self.alacaklilar,
            "borclu": self.borclu, "kume": self.kume, "grup": self.grup, "grup_etiket": grup_etiketi(self.grup), "gun": self.gun,
            "zaman": self.zaman, "eski": self.eski, "hata": self.hata, "sirada": self.sirada.is_some(), "sira_neden": self.sirada,
            "alan": self.alan.iter().map(|a| json!({"m": a.metin, "ek": a.ek})).collect::<Vec<_>>(),
            "avukatlar": self.avukatlar,
        })
    }
}

// ── Süzgeç ve sıralama ──────────────────────────────────────────────────────────────────────────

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

/// Türün bütün süzgeç sütunları: (anahtar, kodlu, sınırlı seçenek).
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

fn sirala_anahtari(s: &Satir, alan: &str, sutunlar: &[Sutun]) -> Option<Anahtar> {
    let metin = |x: &str| (!x.trim().is_empty()).then(|| Anahtar::Metin(tr_sira_anahtari(x.trim())));
    match alan {
        "birim" => metin(&s.birim),
        "dosya_no" => Some(Anahtar::Sayi(i64::from(s.yil), i64::from(s.sira_no))),
        "alacakli" => metin(&s.alacaklilar.join(", ")),
        "borclu" => metin(&s.borclu),
        "kume" => KUMELER.iter().position(|k| k.0 == s.kume).map(|i| Anahtar::Sayi(i as i64, 0)),
        "grup" => GRUPLAR.iter().position(|g| g.0 == s.grup).map(|i| Anahtar::Sayi(i as i64, 0)),
        // Artan = eskiden yeniye (en eski sorgu önce).
        "sorgu" => s.gun.map(|g| Anahtar::Sayi(-g, 0)),
        "avukat" => metin(&s.avukat_ad),
        _ => {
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

/// Seçilen sütuna göre (boşlar sonda); eşitlikte daire, dosya no, borçlu ve kayıt sırası. Varsayılan da budur.
fn sirala(satirlar: &mut [Satir], alan: &str, azalan: bool, sutunlar: &[Sutun]) {
    let yerinde = |a: &Satir, b: &Satir| {
        tr_sira_anahtari(&a.birim)
            .cmp(&tr_sira_anahtari(&b.birim))
            .then((a.yil, a.sira_no).cmp(&(b.yil, b.sira_no)))
            .then(a.bag.cmp(&b.bag))
            .then(a.kayit_sirasi.cmp(&b.kayit_sirasi))
    };
    satirlar.sort_by(|a, b| {
        match (sirala_anahtari(a, alan, sutunlar), sirala_anahtari(b, alan, sutunlar)) {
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

fn suz(satirlar: Vec<Satir>, f: &Filtre, sutunlar: &'static [Sutun]) -> (Vec<Satir>, Sayim) {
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
    sirala(&mut gecen, &f.sirala, f.azalan, sutunlar);
    (gecen, sayim)
}

fn etiket(tur: &str, k: &str, d: &str, sutunlar: &[Sutun]) -> String {
    match (k, d) {
        ("kume", d) => KUMELER.iter().find(|x| x.0 == d).map(|x| x.1).unwrap_or(d).to_string(),
        ("grup", d) => grup_etiketi(d).into(),
        ("yas", "taze") => "Güncel".into(),
        ("yas", "eski") => "Sorgu eskidi".into(),
        ("yas", _) => "(sorgu sonucu yok)".into(),
        ("acilis_yil" | "acilis_ay", "") => "(tarihsiz)".into(),
        ("acilis_ay", d) => d.parse::<usize>().ok().and_then(|n| AYLAR.get(n.wrapping_sub(1))).map(|a| a.to_string()).unwrap_or_else(|| d.into()),
        (k, d) if sutunlar.iter().any(|s| s.k == k && s.kodlu) => alan_etiketi(tur, k, d),
        (_, "") => "(boş)".into(),
        (_, d) => d.to_string(),
    }
}

/// Alt sekme çubuğundaki sayılar: her türde kaydı bulunan borçlu sayısı (kapsamın tamamında).
pub fn sekme_sayilari(satirlar: &[crate::icra_sorgu_liste::Satir]) -> Vec<Value> {
    TURLER
        .iter()
        .map(|(kod, ad)| {
            let n = satirlar.iter().filter(|s| !(*kod == "firma" && s.kurum) && s.sorgu.get(kod).is_some_and(|h| h.durum == "var")).count();
            json!({"kod": kod, "ad": ad, "var": n})
        })
        .collect()
}

/// Türün süzülmüş listesi.
struct Suzulmus {
    tur: &'static str,
    tur_adi: &'static str,
    sutunlar: &'static [Sutun],
    f: Filtre,
    satirlar: Vec<Satir>,
    sayim: Sayim,
    genel_toplam: usize,
    sekmeler: Vec<Value>,
    tazelik_gun: i64,
}

fn suzulmus<C: GenericClient>(c: &mut C, istenen: &str, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Suzulmus, String> {
    let (tur, tur_adi) = TURLER.iter().find(|t| t.0 == istenen).copied().ok_or("Sorgu türü geçersiz.")?;
    let sutunlar = tur_sutunlari(tur).ok_or("Sorgu türü geçersiz.")?;
    let f = Filtre::oku(q, sutunlar);
    let mut k = crate::icra_sorgu_liste::satirlari_oku(c, bugun)?;
    k.satirlar = crate::icra_listeler::suz(k.satirlar, c, f.liste, |s| s.dosya)?;
    // Takibi kesinleşmemiş / durmuş borçlu (istek atılmaz) tür listesinde yalnız o türde eski bir sonucu varsa görünür;
    // yoksa "sorgulanmadı" satırlarını binlerce borçluyla doldururdu. Hepsi "Tümü" alt sekmesinde durur.
    k.satirlar.retain(|s| s.engel.is_none() || s.sorgu.contains_key(tur));
    let sekmeler = sekme_sayilari(&k.satirlar);
    let idler: Vec<i64> = k.satirlar.iter().filter_map(|s| s.sorgu.get(tur)).filter(|h| h.durum == "var").map(|h| h.id).collect();
    let kayitlar = kayitlari_oku(c, tur, &idler)?;
    let hepsi = satirlari_kur(k.satirlar, tur, kayitlar, sutunlar.len(), k.ayar.tazelik_gun);
    let genel_toplam = hepsi.len();
    let (satirlar, sayim) = suz(hepsi, &f, sutunlar);
    Ok(Suzulmus { tur, tur_adi, sutunlar, f, satirlar, sayim, genel_toplam, sekmeler, tazelik_gun: k.ayar.tazelik_gun })
}

/// Alt sekmenin süzgecine uyan satırların borçluları ("<Tür> sorgula…" planının kapsamı).
pub fn suzulen_baglar<C: GenericClient>(c: &mut C, tur: &str, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<HashSet<i64>, String> {
    Ok(suzulmus(c, tur, q, bugun)?.satirlar.iter().map(|s| s.bag).collect())
}

pub fn tur_listesi<C: GenericClient>(c: &mut C, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Value, String> {
    let Suzulmus { tur, tur_adi, sutunlar, f, satirlar, mut sayim, genel_toplam, sekmeler, tazelik_gun } =
        suzulmus(c, q.get("tur").map(String::as_str).unwrap_or(""), q, bugun)?;
    let toplam = satirlar.len();
    let dosya_sayisi = satirlar.iter().map(|s| s.dosya).collect::<HashSet<_>>().len();
    let borclu_sayisi = satirlar.iter().map(|s| s.bag).collect::<HashSet<_>>().len();
    let boyut = f.boyut.clamp(1, 500);
    let sayfa = f.sayfa.max(1);
    let dilim: Vec<Value> = satirlar.iter().skip((sayfa - 1) * boyut).take(boyut).map(Satir::json).collect();
    let mut secenekler = serde_json::Map::new();
    for (a, _, sinirli) in suzgec_sutunlari(sutunlar) {
        let say = sayim.remove(a).unwrap_or_default();
        let liste = secenek_sinirli(say, &|d| etiket(tur, a, d, sutunlar), if sinirli { SECENEK_SINIRI } else { usize::MAX });
        secenekler.insert(a.to_string(), Value::Array(liste));
    }
    let sira_bekleyen: i64 = c.query_one("SELECT count(*) FROM sorgu_sirasi WHERE durum = 'bekliyor'", &[]).map_err(hata)?.get(0);
    let mut yanit = json!({
        "tur": tur, "tur_adi": tur_adi, "toplam": toplam, "dosya_sayisi": dosya_sayisi, "borclu_sayisi": borclu_sayisi, "sayfa": sayfa, "boyut": boyut,
        "satirlar": dilim, "secenekler": secenekler, "secenek_siniri": SECENEK_SINIRI, "genel_toplam": genel_toplam,
        "sutunlar": sutunlar.iter().map(|s| json!({"k": s.k, "ad": s.ad, "kodlu": s.kodlu, "sayi": s.sayi, "tarih": s.tarih, "genis": s.genis})).collect::<Vec<_>>(),
        "gruplar": GRUPLAR.iter().map(|(kod, ad)| json!({"kod": kod, "etiket": ad})).collect::<Vec<_>>(),
        "kumeler": KUMELER.iter().map(|(kod, ad)| json!({"kod": kod, "etiket": ad})).collect::<Vec<_>>(),
        "sekmeler": sekmeler, "tazelik_gun": tazelik_gun, "sira_bekleyen": sira_bekleyen, "bugun": bugun.to_string(),
    });
    crate::avukat_veri::ListeAvukatlari::oku(c)?.yanit_ekle(&mut yanit);
    Ok(yanit)
}

// ── Testler ─────────────────────────────────────────────────────────────────────────────────────

/// Gerçek veritabanı üzerinde senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_kayit as kayit;
    use crate::icra_veri::{dosya_kunyesi_kaydet, KesinlesmeDurumu, YargiTuru};
    let sessiz = |_: &str| {};
    let bugun = chrono::Local::now().date_naive();
    let rec = json!({"dosyaId": "st-901", "dosyaNo": "2026/901", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
                     "birimAdi": "Tür Denemesi İcra Dairesi", "birimId": 98301, "dosyaAcilisTarihi": "01.03.2026"});
    let (d, _) = dosya_kunyesi_kaydet(c, &rec, Some(YargiTuru::Icra.kod())).unwrap();
    let taraflar = vec![
        json!({"adi": "TÜR BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"}),
        json!({"adi": "KAYITLI TÜR", "rol": "Borçlu", "kisiKurum": "Kişi"}),
        json!({"adi": "KAYITSIZ TÜR", "rol": "Borçlu", "kisiKurum": "Kişi"}),
        json!({"adi": "TÜR YAPI LTD. ŞTİ.", "rol": "Borçlu", "kisiKurum": "Kurum"}),
    ];
    kayit::dosya_taraf_kaydet(c, d, &taraflar, &sessiz).unwrap();
    c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE dosya_id = $1 AND rol = 'alacakli'", &[&d]).unwrap();
    c.execute("UPDATE dosya_taraf SET kesinlesme_durumu = $2 WHERE dosya_id = $1 AND rol = 'borclu'", &[&d, &KesinlesmeDurumu::Kesinlesti.kod()]).unwrap();
    let b: Vec<i64> = c.query("SELECT id FROM dosya_taraf WHERE dosya_id = $1 AND rol = 'borclu' ORDER BY sira, id", &[&d]).unwrap().iter().map(|r| r.get(0)).collect();
    let (kayitli, kayitsiz, sirket) = (b[0], b[1], b[2]);
    let sorgu = |c: &mut postgres::Client, bag: i64, tur: &str, durum: &str, gun: i32| -> i64 {
        c.query_one(
            "INSERT INTO borclu_sorgu (dosya_id, borclu_id, sorgu_turu, sorgulama_zamani, durum, hata_metni)
             VALUES ($1, $2, $3, ($4::date - $5::int)::timestamp + interval '10 hours', $6, $7) RETURNING id",
            &[&d, &bag, &tur, &bugun, &gun, &durum, &(if durum == "hata" { "EGM ile bağlantı kurulamadı" } else { "" })],
        )
        .unwrap()
        .get(0)
    };
    // Kayıtlı borçlu: her türde kayıt. Banka sorgusu 40 günlük (eskimiş ama kayıtları listede kalır).
    let s_banka = sorgu(c, kayitli, "banka", "var", 40);
    c.execute("INSERT INTO sorgu_banka (sorgu_id, sira, banka_adi, eft_kodu) VALUES ($1, 1, 'TÜR ZİRAAT', 990010), ($1, 2, 'TÜR KATILIM', 990046), ($1, 3, 'TÜR YENİ BANKA', 990099)", &[&s_banka]).unwrap();
    c.execute("INSERT INTO uyap_banka (id, ad) VALUES (990001, 'TÜR ZİRAAT BANKASI ANONİM ŞİRKETİ') ON CONFLICT DO NOTHING", &[]).unwrap();
    c.execute(
        "INSERT INTO banka_rehberi (eft_kodu, sorgu_adi, uyap_banka_id, durum) VALUES (990010, 'TÜR ZİRAAT', 990001, 'onaylandi'), (990046, 'TÜR KATILIM', NULL, 'listede_yok')
         ON CONFLICT DO NOTHING",
        &[],
    )
    .unwrap();
    let s_arac = sorgu(c, kayitli, "arac", "var", 2);
    c.execute(
        "INSERT INTO sorgu_arac (sorgu_id, sira, plaka, plaka_maskeli, marka, ticari_ad, model_yili, bizim_haciz_tarihi, haciz_sirasi, rehin_sayisi, gecerli_icra_haciz_sayisi, yakalama_var)
         VALUES ($1, 1, '35TUR001', '35****01', 'RENAULT', 'CLIO', '2018', '2026-10-21 10:00+03', 2, 1, 1, true),
                ($1, 2, '', '35****02', 'FORD', 'TRANSIT', '2012', NULL, NULL, 1, 2, false),
                ($1, 3, '35TUR003', '', 'FIAT', 'DOBLO', '2019', NULL, NULL, 0, 0, false)",
        &[&s_arac],
    )
    .unwrap();
    c.execute("UPDATE sorgu_arac SET kamu_haciz_sayisi = 1, dusmus_icra_haciz_sayisi = 3 WHERE sorgu_id = $1 AND sira = 2", &[&s_arac]).unwrap();
    let s_tapu = sorgu(c, kayitli, "tapu", "var", 2);
    let t1: i64 = c
        .query_one("INSERT INTO sorgu_tasinmaz (sorgu_id, sira, il, ilce, mahalle, ada, parsel, nitelik) VALUES ($1, 1, 'İZMİR', 'BORNOVA', 'ERZENE', '1234', '5', 'MESKEN') RETURNING id", &[&s_tapu])
        .unwrap()
        .get(0);
    c.execute(
        "INSERT INTO sorgu_tasinmaz_hisse (tasinmaz_kayit_id, sira, pay, payda, elbirligi, ipotek_sayisi, kamu_aday_sayisi, gecerli_icra_haciz_sayisi, tedbir_var)
         VALUES ($1, 1, '1,000', '2,000', true, 1, 1, 1, true)",
        &[&t1],
    )
    .unwrap();
    c.execute("INSERT INTO sorgu_tasinmaz (sorgu_id, sira, il, ilce, mahalle, ada, parsel, nitelik, ayrinti_hatasi) VALUES ($1, 2, 'MANİSA', 'SALİHLİ', 'KABAZLI', '210', '14', 'TARLA', 'hisse okunamadı')", &[&s_tapu]).unwrap();
    let s_sgk = sorgu(c, kayitli, "sgk", "var", 2);
    let alt = |c: &mut postgres::Client, tur: &str| -> i64 { c.query_one("INSERT INTO sorgu_sgk_alt (sorgu_id, alt_tur, durum) VALUES ($1, $2, 'var') RETURNING id", &[&s_sgk, &tur]).unwrap().get(0) };
    let a1 = alt(c, "ssk_calisan");
    c.execute("INSERT INTO sorgu_sgk_calisma (alt_id, kapsam, isyeri_unvan, son_ise_giris, isten_cikis) VALUES ($1, '4A', 'TÜR TEKSTİL LTD. ŞTİ.', '2025-09-01', NULL)", &[&a1]).unwrap();
    let a2 = alt(c, "ssk_emekli");
    c.execute("INSERT INTO sorgu_sgk_emeklilik (alt_id, kapsam, banka, sube, aylik_baslangic, aylik) VALUES ($1, '4A', 'ZİRAAT BANKASI', 'BORNOVA', '2019-03-01', 16881.5)", &[&a2]).unwrap();
    let a3 = alt(c, "isyeri");
    c.execute("INSERT INTO sorgu_sgk_isyeri (alt_id, unvan, il) VALUES ($1, 'TÜR BAKKAL', '035')", &[&a3]).unwrap();
    let s_haciz = sorgu(c, kayitli, "sgk_haciz", "var", 2);
    c.execute("INSERT INTO sorgu_sgk_haciz (sorgu_id, sira, kayit_turu, talep_eklenebilir) VALUES ($1, 1, 'SSK SİGORTALISI (AKTİF)', true), ($1, 2, 'GSS SİGORTALISI', false)", &[&s_haciz]).unwrap();
    let s_posta = sorgu(c, kayitli, "posta_ceki", "var", 2);
    c.execute(
        "INSERT INTO sorgu_posta_ceki (sorgu_id, sira, hesap_sube, hesap_bakiye, haciz_koyan, haciz_tarihi, haciz_tutar)
         VALUES ($1, 1, 'BORNOVA PTT', 1234567.5, 'İZMİR 5. İCRA DAİRESİ 2024/77', '2026-02-03', 9500), ($1, 2, '', NULL, '', NULL, NULL)",
        &[&s_posta],
    )
    .unwrap();
    let s_firma = sorgu(c, kayitli, "firma", "var", 2);
    c.execute(
        "INSERT INTO sorgu_firma (sorgu_id, sira, firma_unvani, tur, ortaklik_turu, aktif_pasif, baslangic)
         VALUES ($1, 1, 'TÜR YEDEK PARÇA LTD. ŞTİ.', 'ORTAK', 'GERÇEK ORTAK', 'Aktif', '2024-12-31'), ($1, 2, 'TÜR YEDEK PARÇA LTD. ŞTİ.', 'TEMSILCI', 'Müdür', 'Aktif', '2023-06-05')",
        &[&s_firma],
    )
    .unwrap();
    let s_icra = sorgu(c, kayitli, "icra_dosyasi", "var", 2);
    c.execute(
        "INSERT INTO sorgu_icra_dosyasi (sorgu_id, sira, birim_adi, dosya_no, dosya_tur, durum, acilis, takip_yolu)
         VALUES ($1, 1, 'Antalya Genel İcra Dairesi', '2025/1234', 'İcra Dosyası', 'Açık', '2025-04-30 09:00+03', 'Kambiyo'),
                ($1, 2, 'Bakırköy 7. İcra Dairesi', '2025/880', 'Talimat Dosyası', 'Kapalı', '2024-05-12 09:00+03', '')",
        &[&s_icra],
    )
    .unwrap();
    // Kayıtsız borçlu: banka yok (taze), araç yok (40 gün: eskidi), tapu sorgulanamadı; kalanı sorgulanmamış.
    sorgu(c, kayitsiz, "banka", "yok", 1);
    sorgu(c, kayitsiz, "arac", "yok", 40);
    sorgu(c, kayitsiz, "tapu", "hata", 1);
    // Şirket: SGK kaydı var ama satırları yok (özetle tek satır). Sırada bekleyen banka sorgusu.
    let s_sgk2 = sorgu(c, sirket, "sgk", "var", 3);
    c.execute("INSERT INTO sorgu_sgk_alt (sorgu_id, alt_tur, durum) VALUES ($1, 'isyeri', 'var')", &[&s_sgk2]).unwrap();
    c.execute("INSERT INTO sorgu_sirasi (dosya_id, borclu_id, tur, neden) VALUES ($1, $2, 'banka', 'hak bitti (deneme)')", &[&d, &sirket]).unwrap();

    let liste = |c: &mut postgres::Client, tur: &str, ek: &[(&str, &str)]| -> Value {
        let mut m: HashMap<String, String> = ek.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        m.insert("tur".into(), tur.into());
        m.entry("birim".into()).or_insert_with(|| "Tür Denemesi".into());
        tur_listesi(c, &m, bugun).unwrap()
    };
    let hucreler = |v: &Value, i: usize| -> Vec<String> { v["satirlar"][i]["alan"].as_array().unwrap().iter().map(|a| a["m"].as_str().unwrap().to_string()).collect() };
    let adet = |v: &Value, sutun: &str, deger: &str| v["secenekler"][sutun].as_array().unwrap().iter().find(|o| o["deger"] == deger).map(|o| o["adet"].as_i64().unwrap()).unwrap_or(0);
    assert!(tur_listesi(c, &HashMap::from([("tur".to_string(), "mernis".to_string())]), bugun).is_err());

    // Banka: üç banka satırı + kayıtsız borçlu (yok) + şirket (sorgulanmadı, sırada). Eskimiş sorgunun kayıtları listede.
    let v = liste(c, "banka", &[]);
    assert_eq!((&v["toplam"], &v["dosya_sayisi"], &v["borclu_sayisi"], &v["tur_adi"]), (&json!(5), &json!(1), &json!(3), &json!("Banka")), "{v}");
    assert_eq!(v["sutunlar"].as_array().unwrap().iter().map(|s| s["ad"].as_str().unwrap()).collect::<Vec<_>>(), vec!["Banka", "UYAP Haciz Listesinde"]);
    assert_eq!((hucreler(&v, 0), hucreler(&v, 1), hucreler(&v, 2)),
               (vec!["TÜR ZİRAAT".to_string(), "Var".into()], vec!["TÜR KATILIM".to_string(), "Listede yok".into()], vec!["TÜR YENİ BANKA".to_string(), "Bilinmiyor".into()]));
    assert_eq!((&v["satirlar"][0]["grup"], &v["satirlar"][0]["eski"], &v["satirlar"][0]["gun"]), (&json!("var"), &json!(true), &json!(40)));
    assert!(v["satirlar"][0]["alan"][1]["ek"].as_str().unwrap().contains("TÜR ZİRAAT BANKASI ANONİM ŞİRKETİ"));
    assert_eq!((&v["satirlar"][3]["grup"], &v["satirlar"][3]["alan"], &v["satirlar"][3]["eski"]), (&json!("yok"), &json!([]), &json!(false)));
    assert_eq!((&v["satirlar"][4]["grup"], &v["satirlar"][4]["sirada"], &v["satirlar"][4]["sira_neden"]), (&json!("sorgulanmadi"), &json!(true), &json!("hak bitti (deneme)")));
    assert_eq!((adet(&v, "grup", "var"), adet(&v, "grup", "yok"), adet(&v, "grup", "sorgulanmadi"), adet(&v, "yas", "eski"), adet(&v, "yas", "taze")), (3, 1, 1, 3, 1));
    assert_eq!((adet(&v, "uyap", "var"), adet(&v, "uyap", "yok"), adet(&v, "uyap", "bilinmiyor")), (1, 1, 1));
    // Süzgeçler: durum, tazelik, türe özgü sütun (kodlu ve yazı), sıralama.
    assert_eq!(liste(c, "banka", &[("grup", "var")])["toplam"], 3);
    assert_eq!(liste(c, "banka", &[("yas", "eski")])["toplam"], 3);
    assert_eq!(liste(c, "banka", &[("uyap", "yok\nbilinmiyor")])["toplam"], 2);
    assert_eq!(hucreler(&liste(c, "banka", &[("banka", "katılım")]), 0)[0], "TÜR KATILIM");
    assert_eq!(hucreler(&liste(c, "banka", &[("sirala", "banka"), ("yon", "azalan")]), 0)[0], "TÜR ZİRAAT");
    assert_eq!(hucreler(&liste(c, "banka", &[("sirala", "banka")]), 0)[0], "TÜR KATILIM", "boş hücreli satırlar sonda");
    let s = v["sekmeler"].as_array().unwrap().iter().map(|x| (x["kod"].as_str().unwrap().to_string(), x["var"].as_i64().unwrap())).collect::<HashMap<_, _>>();
    assert!(s["banka"] >= 1 && s["sgk"] >= 2 && s["firma"] >= 1, "{s:?}");

    // Araç: haczimiz 2. sırada; haczimiz yoksa bugün konursa alınacak sıra; maskeli plaka; yakalama.
    let v = liste(c, "arac", &[("grup", "var")]);
    assert_eq!(v["toplam"], 3, "{v}");
    assert_eq!(hucreler(&v, 0), vec!["35TUR001", "RENAULT CLIO", "2018", "haczimiz 2. sırada (21.10.2026) · 1 rehin · 1 geçerli icra haczi", "Var", ""]);
    assert_eq!(hucreler(&v, 1), vec!["35****02", "FORD TRANSIT", "2012", "1 rehin · 1 kamu haczi · 2 geçerli icra haczi (3 düşmüş)", "Yok", "5."]);
    assert_eq!(hucreler(&v, 2), vec!["35TUR003", "FIAT DOBLO", "2019", "hacizsiz", "Yok", "1."]);
    assert_eq!((adet(&v, "haciz", "bizim"), adet(&v, "haciz", "yuklu"), adet(&v, "haciz", "temiz"), adet(&v, "model", "2012")), (1, 1, 1, 1));
    assert_eq!(hucreler(&liste(c, "arac", &[("haciz", "temiz")]), 0)[0], "35TUR003");
    assert_eq!(hucreler(&liste(c, "arac", &[("grup", "var"), ("sirala", "hsira")]), 0)[0], "35TUR003", "sıra sayısal sıralanır");
    assert_eq!(hucreler(&liste(c, "arac", &[("grup", "var"), ("sirala", "hsira"), ("yon", "azalan")]), 0)[0], "35****02");
    // Kayıtsız borçlunun araç sorgusu 40 günlük: "yok" ve eskimiş.
    let v = liste(c, "arac", &[("yas", "eski")]);
    assert_eq!((&v["toplam"], &v["satirlar"][0]["grup"], &v["satirlar"][0]["borclu"]), (&json!(1), &json!("yok"), &json!("KAYITSIZ TÜR")));

    // Tapu: hisse başına satır; pay sadeleşir; ipotek ve kamu adayı; uyarılar çok değerli; hissesi okunamayan taşınmaz.
    let v = liste(c, "tapu", &[]);
    assert_eq!(v["toplam"], 4, "{v}");
    assert_eq!(hucreler(&v, 0), vec!["İZMİR BORNOVA ERZENE · 1234/5", "MESKEN", "1/2", "1 ipotek · 1 geçerli icra haczi · 1 kamu haczi olabilir · tedbir", "elbirliği, tedbir, kamu haczi olabilir", "3."]);
    assert_eq!(hucreler(&v, 1), vec!["MANİSA SALİHLİ KABAZLI · 210/14", "TARLA", "", "ayrıntı alınamadı", "", ""]);
    assert_eq!((&v["satirlar"][2]["grup"], &v["satirlar"][2]["hata"]), (&json!("engel"), &json!("EGM ile bağlantı kurulamadı")));
    assert_eq!((adet(&v, "uyari", "elbirliği"), adet(&v, "uyari", "tedbir"), adet(&v, "grup", "engel")), (1, 1, 1));
    assert_eq!(liste(c, "tapu", &[("uyari", "tedbir")])["toplam"], 1);

    // SGK: çalışma, emeklilik ve işyeri kayıtları; satırları olmayan "kayıt var" sorgusu özetle tek satır.
    let v = liste(c, "sgk", &[("grup", "var")]);
    assert_eq!(v["toplam"], 4, "{v}");
    assert_eq!(hucreler(&v, 0), vec!["4/A çalışan", "TÜR TEKSTİL LTD. ŞTİ.", "01.09.2025", ""]);
    assert_eq!(hucreler(&v, 1), vec!["4/A emekli", "ZİRAAT BANKASI · BORNOVA", "01.03.2019", ""]);
    assert!(v["satirlar"][1]["alan"][1]["ek"].as_str().unwrap().contains("aylık 16.881,50 TL"));
    assert_eq!(hucreler(&v, 2)[..2], ["İşyeri (işveren)".to_string(), "TÜR BAKKAL".to_string()]);
    assert_eq!((&v["satirlar"][3]["borclu"], hucreler(&v, 3)[0].as_str()), (&json!("TÜR YAPI LTD. ŞTİ."), "işyeri"));
    assert_eq!(adet(&v, "kapsam", "4/A emekli"), 1);
    assert_eq!(hucreler(&liste(c, "sgk", &[("grup", "var"), ("sirala", "baslangic")]), 0)[0], "4/A emekli", "tarih eskiden yeniye");

    // SGK Haciz, Posta Çeki, Firma, İcra Dosyası.
    let v = liste(c, "sgk_haciz", &[("grup", "var")]);
    assert_eq!((hucreler(&v, 0), hucreler(&v, 1)), (vec!["SSK SİGORTALISI (AKTİF)".to_string(), "Evet".into()], vec!["GSS SİGORTALISI".to_string(), "Hayır".into()]));
    assert_eq!(liste(c, "sgk_haciz", &[("talep", "evet")])["toplam"], 1);
    let v = liste(c, "posta_ceki", &[("grup", "var")]);
    assert_eq!(hucreler(&v, 0), vec!["BORNOVA PTT", "1.234.567,50 TL", "İZMİR 5. İCRA DAİRESİ 2024/77 · 03.02.2026 · 9.500,00 TL"]);
    assert_eq!(hucreler(&v, 1), vec!["(şube bilgisi yok)", "", "yok"]);
    // Firma: kurum borçlu listede yok (yapılmaz); aynı şirkette iki rol iki satır.
    let v = liste(c, "firma", &[]);
    assert_eq!(v["toplam"], 3, "{v}");
    assert!(v["satirlar"].as_array().unwrap().iter().all(|s| s["borclu"] != "TÜR YAPI LTD. ŞTİ."));
    assert_eq!(hucreler(&v, 0), vec!["TÜR YEDEK PARÇA LTD. ŞTİ.", "Ortak", "Aktif", "31.12.2024"]);
    assert_eq!((hucreler(&v, 1)[1].as_str(), v["satirlar"][1]["alan"][1]["ek"].as_str()), ("Temsilci", Some("Müdür")));
    assert_eq!(liste(c, "firma", &[("rol", "Temsilci")])["toplam"], 1);
    let v = liste(c, "icra_dosyasi", &[("grup", "var")]);
    assert_eq!(hucreler(&v, 0), vec!["Antalya Genel İcra Dairesi 2025/1234", "İcra Dosyası", "Açık", "30.04.2025", "Kambiyo"]);
    assert_eq!((adet(&v, "ddurum", "Kapalı"), liste(c, "icra_dosyasi", &[("dtur", "Talimat Dosyası")])["toplam"].clone()), (1, json!(1)));
    assert_eq!(hucreler(&liste(c, "icra_dosyasi", &[("grup", "var"), ("sirala", "dacilis")]), 0)[2], "Kapalı");
    // Sayfalama ve sorgu tarihine göre sıralama.
    let v = liste(c, "banka", &[("boyut", "2"), ("sayfa", "2")]);
    assert_eq!((v["satirlar"].as_array().unwrap().len(), &v["sayfa"], &v["toplam"]), (2, &json!(2), &json!(5)));
    assert_eq!(liste(c, "banka", &[("sirala", "sorgu")])["satirlar"][0]["gun"], 40, "eskiden yeniye");
    assert_eq!((v["sutunlar"][0]["tarih"].clone(), liste(c, "sgk", &[])["sutunlar"][2]["tarih"].clone()), (json!(false), json!(true)));
    // "<Tür> sorgula…": plan alt sekmenin süzgecindeki borçlular için ve yalnız o tür için yapılır.
    let q = |ek: &[(&str, &str)]| -> HashMap<String, String> {
        let mut m: HashMap<String, String> = ek.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        m.insert("birim".into(), "Tür Denemesi".into());
        m
    };
    assert_eq!(suzulen_baglar(c, "banka", &q(&[("grup", "sorgulanmadi")]), bugun).unwrap(), HashSet::from([sirket]));
    assert_eq!(suzulen_baglar(c, "banka", &q(&[("uyap", "yok")]), bugun).unwrap(), HashSet::from([kayitli]));
    assert_eq!(suzulen_baglar(c, "arac", &q(&[("yas", "eski")]), bugun).unwrap(), HashSet::from([kayitsiz]));
    let plan = |c: &mut postgres::Client, alt: &str, suzgec: Value, eksik: bool| -> Value {
        crate::icra_sorgu_sira::plan_govdeden(c, &json!({"alt": alt, "suzgec": suzgec, "turler": ["banka", "arac", "tapu"], "eksik": eksik}), bugun).unwrap()
    };
    // Araç sekmesinde "sorgu eskidi" süzgeci: yalnız kayıtsız borçlunun aracı yeniden sorulur (türler alt sekmeye iner).
    let p = plan(c, "arac", json!({"birim": "Tür Denemesi", "yas": "eski"}), true);
    assert_eq!((&p["satir"], &p["sorgu"], &p["turler"].as_array().unwrap().len(), &p["turler"][0]["kod"]), (&json!(1), &json!(1), &1, &json!("arac")), "{p}");
    // Banka sekmesinde süzgeçsiz: kayıtlının bankası eskimiş (40 gün), şirketinki sırada, kayıtsızınki taze.
    let p = plan(c, "banka", json!({"birim": "Tür Denemesi"}), true);
    assert_eq!((&p["satir"], &p["sorgu"], &p["taze"], &p["sirada"]), (&json!(3), &json!(1), &json!(1), &json!(1)), "{p}");
    // Sıraya alma da alt sekmeden: yalnız o türün kalemi eklenir.
    let v2 = crate::icra_sorgu_sira::siraya_al(c, &json!({"alt": "tapu", "suzgec": {"birim": "Tür Denemesi", "grup": "engel"}}), bugun).unwrap();
    assert_eq!(v2["eklenen"], 1, "{v2}");
    let (kalem_bag, kalem_tur): (i64, String) = {
        let r = c.query_one("SELECT borclu_id, tur FROM sorgu_sirasi WHERE dosya_id = $1 AND durum = 'bekliyor' AND tur = 'tapu'", &[&d]).unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!((kalem_bag, kalem_tur.as_str()), (kayitsiz, "tapu"));
    assert!(crate::icra_sorgu_sira::plan_govdeden(c, &json!({"alt": "mernis", "suzgec": {}}), bugun).is_err());
    c.execute("DELETE FROM sorgu_sirasi WHERE dosya_id = $1", &[&d]).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bicimler() {
        assert_eq!((para(0.0), para(9500.0), para(1234567.5), para(-12.345)), ("0,00".to_string(), "9.500,00".into(), "1.234.567,50".into(), "-12,35".into()));
        assert_eq!((pay_yaz("371,000", "25344,000"), pay_yaz("1", "1"), pay_yaz("1,5", "3"), pay_yaz("", "")), ("371/25344".to_string(), "tam".into(), "1,5/3".into(), String::new()));
    }

    #[test]
    fn yuk_ozetleri() {
        let (m, k, s) = yuk_ozeti(&Yuk::default(), "rehin");
        assert_eq!((m.as_str(), k, s), ("hacizsiz", "temiz", Some(1)));
        // Haczimiz geçerli: sıramız yazılır, "konursa" sırası yoktur.
        let y = Yuk { bizim_tarih: Some("21.10.2026".into()), sira: Some(2), rehin: 1, icra_gecerli: 1, ..Yuk::default() };
        let (m, k, s) = yuk_ozeti(&y, "rehin");
        assert_eq!((m.as_str(), k, s), ("haczimiz 2. sırada (21.10.2026) · 1 rehin · 1 geçerli icra haczi", "bizim", None));
        // Haczimiz düşmüş: yeniden konursa önde geçerli olanlar sayılır (düşmüş hacizler sayılmaz).
        let y = Yuk { bizim_tarih: Some("01.02.2025".into()), bizim_dustu: true, kamu: 1, icra_gecerli: 2, icra_dusmus: 4, ihtiyati: 1, ..Yuk::default() };
        let (m, k, s) = yuk_ozeti(&y, "ipotek");
        assert_eq!((m.as_str(), k, s), ("haczimiz düşmüş (01.02.2025) · 1 kamu haczi · 2 geçerli icra haczi (4 düşmüş) · 1 ihtiyati haciz", "dusmus", Some(5)));
        // Kamu haczi adayı icra hacizleri içinde sayılıdır: ayrıca öne eklenmez.
        let y = Yuk { rehin: 1, kamu_aday: 1, icra_gecerli: 1, tedbir: true, ..Yuk::default() };
        assert_eq!(yuk_ozeti(&y, "ipotek"), ("1 ipotek · 1 geçerli icra haczi · 1 kamu haczi olabilir · tedbir".to_string(), "yuklu", Some(3)));
        assert_eq!(yuk_ozeti(&Yuk { ayrinti_hatasi: "zaman aşımı".into(), ..Yuk::default() }, "rehin").1, "bilinmiyor");
    }

    #[test]
    fn sutun_anahtarlari_cakismaz() {
        let ayrik = ["tur", "sira", "sirala", "yon", "sayfa", "boyut", "liste", "acilis_bas", "acilis_son"];
        for (tur, _) in TURLER {
            let s = tur_sutunlari(tur).unwrap();
            let mut gorulen: HashSet<&str> = ORTAK.iter().map(|o| o.0).collect();
            for c in s {
                assert!(!ayrik.contains(&c.k), "{tur}: {} sorgu parametresiyle çakışıyor", c.k);
                assert!(gorulen.insert(c.k), "{tur}: {} anahtarı yineleniyor", c.k);
            }
        }
        assert!(tur_sutunlari("mernis").is_none());
        assert_eq!(alan_etiketi("arac", "haciz", "temiz"), "Hacizsiz");
        assert_eq!((alan_etiketi("sgk_haciz", "talep", "evet"), alan_etiketi("arac", "yakalama", "yok")), ("Evet".to_string(), "Yok".to_string()));
    }
}
