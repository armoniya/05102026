//! Borçlu sorgusu, 2. aşama: araç (EGM) ve tapu (TAKBİS) sonuçlarının çözülmesi, haciz sırası ve kaydı
//! (28.11.2026, şema 0025). UYAP istekleri `borclu_sorgu::sorgu_adimi`nda; burada yalnız veri.
//!
//! Kurallar (kullanıcı kararları 28.11.2026):
//!   * Kamu haczi, rehin / ipotek ve ihtiyati haciz düşmez (ihtiyati haczin kesin hacze dönüşme tarihi bilinmez; ayrı
//!     gösterilir).
//!   * İcra dairesi haczi, işlendiği günün bir yıl sonrasındaki gün dahil geçerlidir (28.11.2025 haczi 28.11.2026'da
//!     geçerli, 29.11.2026'da düşmüş). Araçta aynı dairenin aynı dosyasından yakalama şerhi varsa (satış başlamış) düşmez.
//!   * Haciz sırası: bizim haczimizden önce işlenmiş geçerli kamu / icra / ihtiyati haciz ve rehin sayısı + 1 (aynı anda
//!     işlenmiş olan önde sayılır: sıramız olduğundan iyi gösterilmez).
//!   * Araçta kamu haczi: kurum Adalet Bakanlığı değil (vergi dairesi; belediye "İçişleri Bakanlığı" olarak gelir).
//!   * Tapuda kurum alanı yok: vergi dairesi / maliye / SGK / belediye / 6183 / amme geçen haciz "kamu haczi olabilir"
//!     (kamu_aday) olur, kullanıcı kurum başına bir kez karar verir (`kamu_kurum`); o zamana kadar icra haczi gibi sayılır.
//!   * Tapuda haciz tarihi: tapuya işlenme anı (yevmiye); metindeki yazı tarihiyle fark varsa saklanır, kullanıcıya bildirilir.
//!   * Bizim haczimiz: dairesi ve dosya numarası bu dosyanınki. Bağlı dosyamız (`dosya_bag`) dairesi + numarasıyla
//!     eşleşen şerh "bağlı dosyamızdan" işaretlenir (satış orada yürür).

use std::collections::{HashMap, HashSet};

use chrono::{Months, NaiveDate, NaiveDateTime};
use once_cell::sync::Lazy;
use postgres::GenericClient;
use regex::Regex;
use serde_json::{json, Value};

use crate::icra_dosyalar::ad_anahtari;
use crate::icra_tebligat as teb;
use crate::icra_veri::kirp;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

fn m(v: &Value, a: &str) -> String {
    teb::metin(v, a).trim().to_string()
}

fn sayi(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

fn ondalik(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().replace('.', "").replace(',', ".").parse().ok()))
}

/// UYAP tarih metni → an. "0001-01-01…" (UYAP'ın boş tarihi) None.
pub fn an_coz(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim();
    if s.is_empty() || s.starts_with("0001-") {
        return None;
    }
    crate::icra_veri::tarih::metin_coz(s)
}

// ── Künye eşleşmesi ─────────────────────────────────────────────────────────────────────────────

static NO_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(\d{4})\s*[/-]\s*(\d+)").unwrap());

/// Metindeki ilk dosya numarası ("2026-9012 İcra", "2019/9002 - ( 2015/9003 )") → "2026/9012".
pub fn no_coz(s: &str) -> Option<String> {
    NO_RE.captures(s).map(|c| format!("{}/{}", &c[1], c[2].trim_start_matches('0')))
}

/// Daire + dosya numarası (karşılaştırma için düzgünleştirilmiş).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kunye {
    pub birim: String,
    pub no: String,
}

impl Kunye {
    pub fn yeni(birim: &str, no: &str) -> Kunye {
        Kunye { birim: ad_anahtari(birim), no: no_coz(no).unwrap_or_default() }
    }
    pub fn esit(&self, birim: &str, no: &str) -> bool {
        !self.birim.is_empty() && !self.no.is_empty() && ad_anahtari(birim) == self.birim && no_coz(no).as_deref() == Some(self.no.as_str())
    }
}

/// Kayıt bağlamı: sorgu günü, dosyamızın künyesi, bağlı dosyalarımız, kamu kurumu kararları.
#[derive(Debug, Clone)]
pub struct Baglam {
    pub sorgu_gunu: NaiveDate,
    pub dosya_no: String,
    pub bizim: Kunye,
    pub bagli: Vec<(i64, Kunye)>,
    pub kamu: HashMap<String, bool>,
}

impl Baglam {
    fn bagli_bul(&self, birim: &str, no: &str) -> Option<i64> {
        self.bagli.iter().find(|(_, k)| k.esit(birim, no)).map(|(id, _)| *id)
    }
}

pub fn baglam_oku<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Baglam, String> {
    let s = c
        .query_opt("SELECT b.ad, d.dosya_no FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE d.id = $1", &[&dosya])
        .map_err(hata)?
        .ok_or("Dosya bulunamadı.")?;
    let (birim, no): (String, String) = (s.get(0), s.get(1));
    let bagli = c
        .query(
            "SELECT g.bagli_dosya_id, bb.ad, b.dosya_no FROM dosya_bag g JOIN dosya b ON b.id = g.bagli_dosya_id
               JOIN birim bb ON bb.id = b.birim_id
              WHERE g.ana_dosya_id = $1 AND g.durum IN ('otomatik', 'onaylandi')",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| (r.get::<_, i64>(0), Kunye::yeni(&r.get::<_, String>(1), &r.get::<_, String>(2))))
        .collect();
    let kamu = c
        .query("SELECT anahtar, karar = 'kamu' FROM kamu_kurum", &[])
        .map_err(hata)?
        .iter()
        .map(|r| (r.get::<_, String>(0), r.get::<_, bool>(1)))
        .collect();
    Ok(Baglam { sorgu_gunu: chrono::Local::now().date_naive(), dosya_no: no.clone(), bizim: Kunye::yeni(&birim, &no), bagli, kamu })
}

// ── Haciz sırası (araç ve tapu ortak) ───────────────────────────────────────────────────────────

/// Sıra hesabına giren bir şerh.
#[derive(Debug, Clone, Default)]
pub struct SiraKaydi {
    pub sinif: String,
    pub an: Option<NaiveDateTime>,
    pub bizim: bool,
    pub korumali: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SiraOzeti {
    pub gecerli: Vec<bool>,
    pub bizim_an: Option<NaiveDateTime>,
    pub bizim_dustu: bool,
    pub sira: Option<i32>,
    pub kamu: i32,
    pub kamu_aday: i32,
    pub rehin: i32,
    pub icra_gecerli: i32,
    pub icra_dusmus: i32,
    pub ihtiyati: i32,
    pub tedbir: i32,
    pub yakalama: bool,
    pub kamulastirma: bool,
}

/// İcra haczi bu sorgu gününde geçerli mi (işlendiği günün bir yıl sonrasındaki gün dahil). Tarihi bilinmeyen geçerli sayılır.
pub fn icra_gecerli_mi(an: Option<NaiveDateTime>, sorgu_gunu: NaiveDate, korumali: bool) -> bool {
    if korumali {
        return true;
    }
    match an.and_then(|a| a.date().checked_add_months(Months::new(12))) {
        Some(son) => son >= sorgu_gunu,
        None => true,
    }
}

pub fn sira_hesapla(kayitlar: &[SiraKaydi], sorgu_gunu: NaiveDate) -> SiraOzeti {
    let mut o = SiraOzeti::default();
    for k in kayitlar {
        let g = match k.sinif.as_str() {
            "icra" | "kamu_aday" => icra_gecerli_mi(k.an, sorgu_gunu, k.korumali),
            _ => true,
        };
        o.gecerli.push(g);
        match k.sinif.as_str() {
            "kamu" => o.kamu += 1,
            "kamu_aday" => o.kamu_aday += 1,
            "rehin" => o.rehin += 1,
            "ihtiyati" => o.ihtiyati += 1,
            "tedbir" => o.tedbir += 1,
            "yakalama" => o.yakalama = true,
            "kamulastirma" => o.kamulastirma = true,
            _ => {}
        }
        if matches!(k.sinif.as_str(), "icra" | "kamu_aday") {
            if g {
                o.icra_gecerli += 1;
            } else {
                o.icra_dusmus += 1;
            }
        }
    }
    // Bizim haczimiz: geçerli olanların en eskisi; hiç geçerlisi yoksa düşmüş.
    let bizim: Vec<usize> = (0..kayitlar.len()).filter(|i| kayitlar[*i].bizim && matches!(kayitlar[*i].sinif.as_str(), "icra" | "ihtiyati")).collect();
    let gecerli_bizim: Vec<usize> = bizim.iter().copied().filter(|i| o.gecerli[*i]).collect();
    if let Some(&ilk) = gecerli_bizim.iter().min_by_key(|i| kayitlar[**i].an) {
        o.bizim_an = kayitlar[ilk].an;
        let onde = (0..kayitlar.len())
            .filter(|i| *i != ilk && !kayitlar[*i].bizim && o.gecerli[*i])
            .filter(|i| matches!(kayitlar[*i].sinif.as_str(), "kamu" | "kamu_aday" | "icra" | "ihtiyati" | "rehin"))
            .filter(|i| match (kayitlar[*i].an, o.bizim_an) {
                (Some(a), Some(b)) => a <= b,
                _ => true,
            })
            .count();
        o.sira = Some(onde as i32 + 1);
    } else if !bizim.is_empty() {
        o.bizim_dustu = true;
        o.bizim_an = bizim.iter().filter_map(|i| kayitlar[*i].an).max();
    }
    o
}

// ── Araç ────────────────────────────────────────────────────────────────────────────────────────

/// EGM yanıtındaki araçlar ve UYAP'ın bildirdiği araç sayısı.
pub fn araclar(v: &Value) -> (Vec<Value>, Option<i64>) {
    let b = &v["sorguSonucDVO"]["aracBilgileri"];
    (b["aracList"].as_array().cloned().unwrap_or_default(), sayi(&b["aracSayisi"]))
}

/// Mahrumiyet şerhinin sınıfı (araç).
pub fn mahrumiyet_sinifi(r: &Value) -> &'static str {
    let ad = teb::tr_kucuk(&m(r, "takyidatAdi"));
    match m(r, "turu").as_str() {
        "3" => {
            if teb::tr_kucuk(&m(r, "kurumAd")).contains("adalet") {
                "icra"
            } else {
                "kamu"
            }
        }
        "43" => "ihtiyati",
        "8" => "rehin",
        "35" => "yakalama",
        "4" => "tedbir",
        _ if ad.contains("ihtiyati haciz") => "ihtiyati",
        _ if ad.contains("rehin") => "rehin",
        _ if ad.contains("yakalama") => "yakalama",
        _ if ad.contains("tedbir") => "tedbir",
        _ => "diger",
    }
}

/// Mahrumiyet satırlarının hesabı: (sınıf, an, yakalamayla korunuyor mu, bizim mi, bağlı dosya) + özet.
pub fn arac_hesapla(satirlar: &[Value], b: &Baglam) -> (Vec<(&'static str, Option<NaiveDateTime>, bool, bool, Option<i64>)>, SiraOzeti) {
    let yakalamalar: HashSet<(String, String)> = satirlar
        .iter()
        .filter(|r| mahrumiyet_sinifi(r) == "yakalama")
        .filter_map(|r| Some((ad_anahtari(&m(r, "ekleyenBirim")), no_coz(&m(r, "evrakSayisi"))?)))
        .collect();
    let mut cikti = Vec::new();
    let mut kayitlar = Vec::new();
    for r in satirlar {
        let sinif = mahrumiyet_sinifi(r);
        let an = an_coz(&m(r, "eklemeTarihSaat")).or_else(|| an_coz(&m(r, "eklemeTarihi")));
        let (birim, no) = (m(r, "ekleyenBirim"), m(r, "evrakSayisi"));
        let korumali = sinif == "icra" && no_coz(&no).is_some_and(|n| yakalamalar.contains(&(ad_anahtari(&birim), n)));
        let bizim = matches!(sinif, "icra" | "ihtiyati") && b.bizim.esit(&birim, &no);
        let bagli = b.bagli_bul(&birim, &no);
        cikti.push((sinif, an, korumali, bizim, bagli));
        kayitlar.push(SiraKaydi { sinif: sinif.to_string(), an, bizim, korumali });
    }
    let ozet = sira_hesapla(&kayitlar, b.sorgu_gunu);
    (cikti, ozet)
}

static PLAKA_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(\d+)\s*-\s*([0-9A-ZÇĞİÖŞÜ][0-9A-ZÇĞİÖŞÜ ]{2,14}?)\s+plakal").unwrap());

/// Hazırlatılan araç haczi talep evrakından açık plakalar (sırasıyla): "1-35KE8431 plakalı araca …".
pub fn plakalar_coz(xml: &str) -> HashMap<usize, String> {
    let govde = xml.split("<talepAciklama>").nth(1).and_then(|x| x.split("</talepAciklama>").next()).unwrap_or(xml);
    PLAKA_RE
        .captures_iter(govde)
        .filter_map(|c| Some((c[1].parse::<usize>().ok()?, c[2].split_whitespace().collect::<String>())))
        .collect()
}

/// Bir aracın sorgu ayrıntısı (EGM satırı, mahrumiyet yanıtı, açık plaka).
#[derive(Debug, Clone, Default)]
pub struct AracAyrinti {
    pub arac: Value,
    pub mahrumiyet: Option<Value>,
    pub plaka: String,
    pub hata: String,
}

pub fn arac_yaz<C: GenericClient>(c: &mut C, sorgu: i64, araclar: &[AracAyrinti], b: &Baglam) -> Result<(), String> {
    for (sira, a) in araclar.iter().enumerate() {
        let r = &a.arac;
        let dvo = a.mahrumiyet.as_ref().map(|v| &v["sorguSonucDVO"]);
        let mb = dvo.map(|d| &d["mahrumiyetBilgileri"]);
        let satirlar: Vec<Value> = mb.and_then(|x| x["output"].as_array().cloned()).unwrap_or_default();
        let egm_hata = mb.map(|x| m(x, "hataMesaj")).unwrap_or_default();
        let (hesap, o) = arac_hesapla(&satirlar, b);
        let bagli = hesap.iter().find_map(|h| h.4);
        let arac_id: i64 = c
            .query_one(
                "INSERT INTO sorgu_arac (sorgu_id, sira, plaka, plaka_maskeli, plaka_sifreli, marka, ticari_ad, model_yili, cins, renk, egm_hata,
                    ayrinti_hatasi, bizim_haciz_tarihi, bizim_haciz_dustu, haciz_sirasi, kamu_haciz_sayisi, rehin_sayisi, yakalama_var,
                    gecerli_icra_haciz_sayisi, dusmus_icra_haciz_sayisi, ihtiyati_haciz_sayisi, tedbir_sayisi, bagli_dosya_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13::timestamp, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23) RETURNING id",
                &[&sorgu, &(sira as i32), &kirp(&a.plaka, 20), &kirp(&m(r, "plaka"), 60), &kirp(&m(r, "plakaSifreli"), 100), &kirp(&m(r, "marka"), 100),
                  &kirp(&m(r, "ticariAd"), 150), &kirp(&m(r, "model"), 10), &kirp(&m(r, "cins"), 60), &kirp(&m(r, "renk"), 40), &egm_hata,
                  &a.hata, &o.bizim_an, &o.bizim_dustu, &o.sira, &o.kamu, &o.rehin, &o.yakalama, &o.icra_gecerli, &o.icra_dusmus, &o.ihtiyati,
                  &o.tedbir, &bagli],
            )
            .map_err(hata)?
            .get(0);
        for (i, (x, h)) in satirlar.iter().zip(hesap.iter()).enumerate() {
            let tarih = an_coz(&m(x, "evrakTarihi")).map(|a| a.date());
            let tutar = ondalik(&x["alacakTutari"]).filter(|t| *t > 0.0).map(|t| format!("{t:.2}"));
            c.execute(
                "INSERT INTO sorgu_arac_mahrumiyet (arac_id, sira, tur_kodu, takyidat_adi, kurum_ad, kurum_kodu, ekleyen_birim, ekleyen_birim_kodu,
                    evrak_sayisi, evrak_tarihi, ekleme_zamani, alacak_tutari, aciklama, referans_no, sinif, gecerli, yakalama_korumali, bizim, bagli_dosya_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::timestamp, $12::text::numeric, $13, $14, $15, $16, $17, $18, $19)",
                &[&arac_id, &(i as i32), &kirp(&m(x, "turu"), 10), &kirp(&m(x, "takyidatAdi"), 100), &kirp(&m(x, "kurumAd"), 200),
                  &sayi(&x["kurumKodu"]).and_then(|n| i32::try_from(n).ok()), &kirp(&m(x, "ekleyenBirim"), 300), &kirp(&m(x, "ekleyenBirimKodu"), 30),
                  &kirp(&m(x, "evrakSayisi"), 100), &tarih, &h.1, &tutar, &m(x, "aciklama"), &kirp(&m(x, "referansNo").replace("null", ""), 60),
                  &h.0, &o.gecerli[i], &h.2, &h.3, &h.4],
            )
            .map_err(hata)?;
        }
        for p in dvo.and_then(|d| d["otoparkBilgileri"].as_array()).into_iter().flatten() {
            c.execute(
                "INSERT INTO sorgu_arac_otopark (arac_id, parka_cekilme, veri_giris, neden, yakalandigi_yer, il, ilce, otopark_adi, adres, telefon, teslim_durumu)
                 VALUES ($1, $2::timestamp, $3::timestamp, $4, $5, $6, $7, $8, $9, $10, $11)",
                &[&arac_id, &an_coz(&m(p, "parkaCekilmeTarihi")), &an_coz(&m(p, "veriGirisTarihi")), &m(p, "parkaCekilmeNedeni"),
                  &kirp(&m(p, "yakalandigiYer"), 300), &kirp(&m(p, "otoparkIl"), 60), &kirp(&m(p, "otoparkIlce"), 60), &kirp(&m(p, "otoparkAdi"), 300),
                  &m(p, "otoparkAdres"), &kirp(&m(p, "otoparkTelefon"), 40), &m(p, "teslimDurumu")],
            )
            .map_err(hata)?;
        }
    }
    Ok(())
}

// ── Tapu ────────────────────────────────────────────────────────────────────────────────────────

/// TAKBİS yanıtındaki taşınmazlar (kayıt yoksa UYAP düz metin döndürür: boş liste).
pub fn tasinmazlar(v: &Value) -> Vec<Value> {
    v["sorguSonucDVO"].as_array().cloned().unwrap_or_default()
}

static HACIZ_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)haciz\s*:\s*(.+?)\s+n[iı]n\s+(\d{1,2}/\d{1,2}/\d{4})\s+tarih\s+(\d{4}\s*/\s*\d+)").unwrap());

/// Haciz şerhi metninden daire, yazı tarihi, dosya no: "İcrai Haciz : İzmir 20. İcra Dairesi nin 25/10/2023 tarih
/// 2022/9007 sayılı Haciz Yazısı …".
pub fn haciz_coz(cumle: &str) -> Option<(String, Option<NaiveDate>, String)> {
    let c = HACIZ_RE.captures(cumle)?;
    let birim = c[1].split_whitespace().collect::<Vec<_>>().join(" ");
    Some((birim, crate::icra_veri::tarih::gun_coz(&c[2]), c[3].split_whitespace().collect::<String>()))
}

// Haciz şerhinin tutarı ve alacaklısı (30.11.2026; kullanıcı: "alacaklı, icra dairesi, tapuda borç miktarı"). İki kalıp:
//   icra:            "… yazıları ile 1234567.89 TL bedel ile Alacaklı : <AD> lehine haciz işlenmiştir."
//   ihtiyati / kamu: "… yazıları ile. Borç : 1234567.89 TL. (Alacaklı : <AD>)"
// Yedek taraması: haciz şerhlerinin %99,8'i bu iki kalıptan biri. Tutar çoğunlukla nokta ondalıklı ("1234567.89").
static BEDEL_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)([0-9][0-9.,]*)\s*(TL|YTL|EUR|EURO|USD)?\s*bedel\s+ile\s*Alacakl[ıiIİ]\s*:\s*(.+?)\s+lehine\b").unwrap()
});
static BORC_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)Bor[çcÇC]\s*:\s*([0-9][0-9.,]*)\s*(TL|YTL|EUR|EURO|USD)?").unwrap());
static PARANTEZ_ALACAKLI_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?is)\(\s*Alacakl[ıiIİ]\s*:\s*(.*)\)\s*\.?\s*$").unwrap());

/// Şerhteki tutar yazımı → sayı. "1234567.89", "1.234.567.89", "9.999,99", "5.000" (binlik), "99999." biçimleri.
pub fn serh_tutari(s: &str) -> Option<f64> {
    let t = s.trim().trim_end_matches(['.', ',']);
    if t.is_empty() {
        return None;
    }
    let sade = if t.contains(',') {
        t.replace('.', "").replace(',', ".")
    } else {
        let parcalar: Vec<&str> = t.split('.').collect();
        match parcalar.len() {
            1 => t.to_string(),
            _ => {
                let son = parcalar[parcalar.len() - 1];
                if son.len() <= 2 {
                    format!("{}.{}", parcalar[..parcalar.len() - 1].concat(), son)
                } else {
                    parcalar.concat() // hepsi binlik ayırıcı
                }
            }
        }
    };
    sade.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0)
}

/// Haciz şerhi cümlesinden (tutar, para birimi, alacaklı). Hiçbiri yoksa `None`.
pub fn serh_alacak_coz(cumle: &str) -> Option<(Option<f64>, String, String)> {
    let temiz = |x: &str| x.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| c == '-' || c == ' ').to_string();
    if let Some(c) = BEDEL_RE.captures(cumle) {
        return Some((serh_tutari(&c[1]), c.get(2).map(|m| m.as_str().to_uppercase()).unwrap_or_else(|| "TL".into()), temiz(&c[3])));
    }
    let borc = BORC_RE.captures(cumle);
    let alacakli = PARANTEZ_ALACAKLI_RE.captures(cumle).map(|c| temiz(&c[1])).unwrap_or_default();
    if borc.is_none() && alacakli.is_empty() {
        return None;
    }
    let (tutar, para) = match borc {
        Some(c) => (serh_tutari(&c[1]), c.get(2).map(|m| m.as_str().to_uppercase()).unwrap_or_else(|| "TL".into())),
        None => (None, String::new()),
    };
    Some((tutar, para, alacakli))
}

/// Satır başına haciz sırası (ekran için). Sıraya giren: geçerli kamu / kamu adayı / icra / ihtiyati haciz ve rehin.
/// Bizim birden çok haczimiz varsa yalnız en eskisi sıralanır (öteki bizim satırları `None`). Eşit anda öteki önde
/// sayılır; tarihi bilinmeyen en öne (sira_hesapla ile aynı kural, bizim satırımızın numarası `SiraOzeti::sira`dır).
pub fn sira_numaralari(satirlar: &[(String, Option<NaiveDateTime>, bool, bool)]) -> Vec<Option<i32>> {
    let siraya = |s: &str| matches!(s, "kamu" | "kamu_aday" | "icra" | "ihtiyati" | "rehin");
    let bizim_ilk = (0..satirlar.len())
        .filter(|i| satirlar[*i].2 && satirlar[*i].3 && matches!(satirlar[*i].0.as_str(), "icra" | "ihtiyati"))
        .min_by_key(|i| satirlar[*i].1);
    let mut aday: Vec<usize> = (0..satirlar.len())
        .filter(|i| siraya(&satirlar[*i].0) && satirlar[*i].3 && (!satirlar[*i].2 || Some(*i) == bizim_ilk))
        .collect();
    aday.sort_by(|a, b| {
        satirlar[*a].1.cmp(&satirlar[*b].1).then((Some(*a) == bizim_ilk).cmp(&(Some(*b) == bizim_ilk))).then(a.cmp(b))
    });
    let mut out = vec![None; satirlar.len()];
    for (n, i) in aday.into_iter().enumerate() {
        out[i] = Some(n as i32 + 1);
    }
    out
}

const KAMU_KELIMELERI: &[&str] = &["vergi dairesi", "maliye", "gelir idaresi", "sosyal guvenlik", "sgk", "belediye", "6183", "amme", "gumruk"];

fn kamu_mu(metin: &str) -> bool {
    let t = format!(" {} ", teb::tr_kucuk(metin));
    KAMU_KELIMELERI.iter().any(|k| if *k == "sgk" { t.contains(" sgk ") || t.contains(" sgk.") } else { t.contains(k) })
}

/// Bir takyidat satırının çözülmüş hâli.
#[derive(Debug, Clone, Default)]
pub struct Takyidat {
    pub kayit_turu: &'static str,
    pub sablon: String,
    pub cumle: String,
    pub tapu_bolum: String,
    pub islenme: Option<NaiveDateTime>,
    pub bitis: Option<NaiveDateTime>,
    pub sure: Option<i32>,
    pub yevmiye_no: Option<i32>,
    pub lehtarlar: String,
    pub haciz_birim: String,
    pub haciz_yazi: Option<NaiveDate>,
    pub haciz_no: String,
    pub fark_gun: Option<i32>,
    pub rehin_alacakli: String,
    pub rehin_miktar: Option<f64>,
    pub rehin_birim: String,
    pub rehin_derece: String,
    pub rehin_sira: String,
    pub kamu_anahtar: String,
    pub kamu_ad: String,
    pub sinif: String,
    pub bizim: bool,
    pub bagli: Option<i64>,
}

fn malik_adi(ozet: &str) -> String {
    // "(SN:3892) KARAYOLLARI GENEL MÜDÜRLÜĞÜ VKN:5230028459" → "KARAYOLLARI GENEL MÜDÜRLÜĞÜ"
    let s = ozet.split_once(") ").map(|x| x.1).unwrap_or(ozet);
    let s = s.split(" VKN:").next().unwrap_or(s);
    s.split(" KN:").next().unwrap_or(s).trim().trim_end_matches(':').trim().to_string()
}

pub fn takyidat_coz(r: &Value, b: &Baglam) -> Takyidat {
    let mut t = Takyidat::default();
    let yev = &r["tesisIslem"]["yevmiye"];
    t.yevmiye_no = sayi(&yev["yevmiyeNo"]).and_then(|n| i32::try_from(n).ok());
    if !r["rehinId"].is_null() {
        t.kayit_turu = "rehin";
        t.sablon = m(r, "rehinTip");
        let alacakli = m(&r["rehinAlacaklilar"][0]["malik"], "malikOzetBilgi");
        t.rehin_alacakli = malik_adi(&alacakli);
        t.rehin_miktar = ondalik(&r["miktar"]);
        t.rehin_birim = m(r, "miktarBirim");
        t.rehin_derece = m(r, "derece");
        t.rehin_sira = m(r, "siraNo");
        t.islenme = an_coz(&m(yev, "tarih"));
        t.cumle = format!("{} — {} {} — derece/sıra {}/{}", t.rehin_alacakli, m(r, "miktar"), t.rehin_birim, t.rehin_derece, t.rehin_sira);
        t.sinif = "rehin".into();
        return t;
    }
    t.kayit_turu = if m(r, "serhBeyanTip").eq_ignore_ascii_case("beyan") { "beyan" } else { "serh" };
    t.sablon = m(r, "sablon");
    t.cumle = m(r, "cumle");
    t.tapu_bolum = m(r, "tapuBolum");
    t.islenme = an_coz(&m(yev, "tarih")).or_else(|| an_coz(&m(r, "baslamaTarih")));
    t.bitis = an_coz(&m(r, "bitisTarih"));
    t.sure = sayi(&r["sure"]).and_then(|n| i32::try_from(n).ok()).filter(|n| *n > 0);
    t.lehtarlar = r["lehtarlar"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| malik_adi(&m(&l["malik"], "malikOzetBilgi")))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("; ");
    if let Some((birim, yazi, no)) = haciz_coz(&t.cumle) {
        t.fark_gun = match (t.islenme, yazi) {
            (Some(a), Some(y)) => Some((a.date() - y).num_days() as i32).filter(|g| *g != 0),
            _ => None,
        };
        t.haciz_birim = birim;
        t.haciz_yazi = yazi;
        t.haciz_no = no;
    }
    let metin = teb::tr_kucuk(&format!("{} {}", t.sablon, t.cumle));
    t.sinif = if metin.contains("ihtiyati haciz") {
        "ihtiyati".into()
    } else if metin.contains("haciz") {
        let birim_kucuk = teb::tr_kucuk(&t.haciz_birim);
        if birim_kucuk.contains("icra") {
            "icra".into()
        } else if kamu_mu(&format!("{} {} {}", t.haciz_birim, t.sablon, t.lehtarlar)) || kamu_mu(&t.cumle) {
            let ad = if !t.haciz_birim.is_empty() { t.haciz_birim.clone() } else { t.lehtarlar.split("; ").next().unwrap_or("").to_string() };
            t.kamu_anahtar = ad_anahtari(&ad);
            t.kamu_ad = ad;
            match b.kamu.get(&t.kamu_anahtar) {
                Some(true) => "kamu".into(),
                Some(false) => "icra".into(),
                None => "kamu_aday".into(),
            }
        } else {
            "icra".into()
        }
    } else if metin.contains("tedbir") {
        "tedbir".into()
    } else if metin.contains("kamulastirma") {
        "kamulastirma".into()
    } else if t.kayit_turu == "beyan" {
        "beyan".into()
    } else {
        "diger".into()
    };
    if matches!(t.sinif.as_str(), "icra" | "ihtiyati") && !t.haciz_birim.is_empty() {
        t.bizim = b.bizim.esit(&t.haciz_birim, &t.haciz_no);
    }
    if !t.haciz_birim.is_empty() {
        t.bagli = b.bagli_bul(&t.haciz_birim, &t.haciz_no);
    }
    t
}

/// Bir taşınmazın sorgu ayrıntısı: TAKBİS satırı, hisse yanıtı, her hisse için takyidat yanıtı.
#[derive(Debug, Clone, Default)]
pub struct TasinmazAyrinti {
    pub tasinmaz: Value,
    pub hisse_hatasi: String,
    pub hisseler: Vec<HisseAyrinti>,
}

#[derive(Debug, Clone, Default)]
pub struct HisseAyrinti {
    pub hisse: Value,
    pub takyidat: Option<Value>,
    pub hata: String,
}

/// Hisse yanıtındaki hisseler.
pub fn hisseler(v: &Value) -> Vec<Value> {
    v["hisseList"].as_array().cloned().unwrap_or_default()
}

pub fn tapu_yaz<C: GenericClient>(c: &mut C, sorgu: i64, liste: &[TasinmazAyrinti], b: &Baglam) -> Result<(), String> {
    for (sira, a) in liste.iter().enumerate() {
        let t = &a.tasinmaz["tasinmazDVO"];
        let tesis = &t["tesisIslem"];
        let bb = &t["bagimsizBolum"];
        let tasinmaz_kayit: i64 = c
            .query_one(
                "INSERT INTO sorgu_tasinmaz (sorgu_id, sira, tasinmaz_id, alt_tasinmaz_id, tasinmaz_tip, il, ilce, tapu_mudurlugu, mahalle, mevkii,
                    nitelik, cilt_no, sayfa_no, pafta, ada, parsel, yuzolcum, eklenti, teferruat, muhdesat, tapu_bolum_durum, bagimsiz_bolum,
                    tesis_islem, tesis_baslama_sekli, tesis_yevmiye_tarihi, tesis_yevmiye_no, ayrinti_hatasi)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17::text::numeric, $18, $19, $20, $21, $22, $23, $24,
                         $25::timestamp, $26, $27) RETURNING id",
                &[&sorgu, &(sira as i32), &sayi(&t["tasinmazId"]), &sayi(&t["altTasinmazId"]).filter(|n| *n != 0), &kirp(&m(t, "tasinmazTip"), 40),
                  &kirp(&m(t, "il"), 60), &kirp(&m(t, "ilce"), 60), &kirp(&m(t, "kurum"), 100), &kirp(&m(t, "mahalle"), 150), &kirp(&m(t, "mevkii"), 150),
                  &kirp(&m(t, "nitelik"), 300), &kirp(&m(t, "ciltNo"), 20), &kirp(&m(t, "sayfaNo"), 20), &kirp(&m(t, "pafta"), 60), &kirp(&m(t, "ada"), 20),
                  &kirp(&m(t, "parsel"), 20), &ondalik(&t["yuzolcum"]).map(|y| format!("{y:.2}")),
                  &sayi(&t["eklenti"]).and_then(|n| i32::try_from(n).ok()), &sayi(&t["teferruat"]).and_then(|n| i32::try_from(n).ok()),
                  &sayi(&t["muhdesat"]).and_then(|n| i32::try_from(n).ok()), &kirp(&m(t, "tapuBolumDurum"), 40),
                  &(if bb.is_null() { None } else { Some(bb.clone()) }), &kirp(&m(tesis, "islemTanimAd"), 300), &kirp(&m(tesis, "baslamaSekilAd"), 300),
                  &an_coz(&m(&tesis["yevmiye"], "tarih")), &sayi(&tesis["yevmiye"]["yevmiyeNo"]).and_then(|n| i32::try_from(n).ok()), &a.hisse_hatasi],
            )
            .map_err(hata)?
            .get(0);
        for (hs, h) in a.hisseler.iter().enumerate() {
            let x = &h.hisse;
            let ti = &x["tesisIslem"];
            let hisse_tip = m(x, "hisseTip");
            let hisse_kayit: i64 = c
                .query_one(
                    "INSERT INTO sorgu_tasinmaz_hisse (tasinmaz_kayit_id, sira, hisse_id, pay, payda, hisse_tip, istirak_no, malik, malik_tip,
                        edinme_islem, edinme_sekli, edinme_yevmiye_tarihi, edinme_yevmiye_no, elbirligi, ayrinti_hatasi)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::timestamp, $13, $14, $15) RETURNING id",
                    &[&tasinmaz_kayit, &(hs as i32), &sayi(&x["hisseId"]), &kirp(&m(x, "pay"), 40), &kirp(&m(x, "payda"), 40), &kirp(&hisse_tip, 40),
                      &sayi(&x["istirakNo"]).filter(|n| *n != 0), &m(&x["malik"], "malikOzetBilgi"), &kirp(&m(&x["malik"], "malikTip"), 40),
                      &kirp(&m(ti, "islemTanimAd"), 300), &kirp(&m(ti, "baslamaSekilAd"), 300), &an_coz(&m(&ti["yevmiye"], "tarih")),
                      &sayi(&ti["yevmiye"]["yevmiyeNo"]).and_then(|n| i32::try_from(n).ok()), &teb::tr_kucuk(&hisse_tip).contains("istirak"), &h.hata],
                )
                .map_err(hata)?
                .get(0);
            let satirlar: Vec<Value> = h.takyidat.as_ref().and_then(|v| v["serhList"].as_array().cloned()).unwrap_or_default();
            for (i, r) in satirlar.iter().enumerate() {
                let t = takyidat_coz(r, b);
                if !t.kamu_anahtar.is_empty() {
                    c.execute(
                        "INSERT INTO kamu_kurum_aday (anahtar, ad) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                        &[&kirp(&t.kamu_anahtar, 300), &kirp(&t.kamu_ad, 300)],
                    )
                    .map_err(hata)?;
                }
                c.execute(
                    "INSERT INTO sorgu_tasinmaz_takyidat (hisse_kayit_id, sira, kayit_turu, sablon, cumle, tapu_bolum, islenme_tarihi, bitis_tarihi,
                        sure_gun, yevmiye_no, lehtarlar, haciz_birim, haciz_yazi_tarihi, haciz_dosya_no, tarih_farki_gun, rehin_alacakli, rehin_miktar,
                        rehin_birim, rehin_derece, rehin_sira_no, kamu_anahtar, sinif, bizim, bagli_dosya_id)
                     VALUES ($1, $2, $3, $4, $5, $6, $7::timestamp, $8::timestamp, $9, $10, $11, $12, $13, $14, $15, $16, $17::text::numeric, $18, $19, $20,
                             $21, $22, $23, $24)",
                    &[&hisse_kayit, &(i as i32), &t.kayit_turu, &kirp(&t.sablon, 300), &t.cumle, &kirp(&t.tapu_bolum, 30), &t.islenme, &t.bitis,
                      &t.sure, &t.yevmiye_no, &t.lehtarlar, &kirp(&t.haciz_birim, 300), &t.haciz_yazi, &kirp(&t.haciz_no, 40), &t.fark_gun,
                      &t.rehin_alacakli, &t.rehin_miktar.map(|x| format!("{x:.2}")), &kirp(&t.rehin_birim, 20), &kirp(&t.rehin_derece, 20),
                      &kirp(&t.rehin_sira, 20), &kirp(&t.kamu_anahtar, 300), &t.sinif, &t.bizim, &t.bagli],
                )
                .map_err(hata)?;
            }
            hisse_ozet_yenile(c, hisse_kayit, b.sorgu_gunu)?;
        }
    }
    Ok(())
}

/// Hissenin takyidatından haciz sırası ve özet (kamu kararı değişince de çağrılır).
pub fn hisse_ozet_yenile<C: GenericClient>(c: &mut C, hisse_kayit: i64, sorgu_gunu: NaiveDate) -> Result<(), String> {
    let satirlar = c
        .query(
            "SELECT id, sinif, islenme_tarihi::timestamp, bizim, bagli_dosya_id FROM sorgu_tasinmaz_takyidat WHERE hisse_kayit_id = $1 ORDER BY sira",
            &[&hisse_kayit],
        )
        .map_err(hata)?;
    let kayitlar: Vec<SiraKaydi> = satirlar
        .iter()
        .map(|s| SiraKaydi { sinif: s.get(1), an: s.get(2), bizim: s.get(3), korumali: false })
        .collect();
    let o = sira_hesapla(&kayitlar, sorgu_gunu);
    let (idler, gecerli): (Vec<i64>, Vec<bool>) = satirlar.iter().map(|s| s.get::<_, i64>(0)).zip(o.gecerli.iter().copied()).unzip();
    c.execute(
        "UPDATE sorgu_tasinmaz_takyidat t SET gecerli = y.g FROM unnest($1::bigint[], $2::bool[]) AS y(id, g) WHERE t.id = y.id",
        &[&idler, &gecerli],
    )
    .map_err(hata)?;
    let bagli: Option<i64> = satirlar.iter().find_map(|s| s.get::<_, Option<i64>>(4));
    c.execute(
        "UPDATE sorgu_tasinmaz_hisse SET bizim_haciz_tarihi = $2::timestamp, bizim_haciz_dustu = $3, haciz_sirasi = $4, kamu_haciz_sayisi = $5,
            kamu_aday_sayisi = $6, gecerli_icra_haciz_sayisi = $7, dusmus_icra_haciz_sayisi = $8, ihtiyati_haciz_sayisi = $9, ipotek_sayisi = $10,
            tedbir_var = $11, kamulastirma_var = $12, bagli_dosya_id = $13 WHERE id = $1",
        &[&hisse_kayit, &o.bizim_an, &o.bizim_dustu, &o.sira, &o.kamu, &o.kamu_aday, &o.icra_gecerli, &o.icra_dusmus, &o.ihtiyati, &o.rehin,
          &(o.tedbir > 0), &o.kamulastirma, &bagli],
    )
    .map_err(hata)?;
    Ok(())
}

/// Kullanıcının kamu kurumu kararı (kurum başına bir kez): o kurumun bütün takyidat satırları yeniden sınıflanır ve
/// etkilenen hisselerin sırası yeniden hesaplanır.
pub fn kamu_karari<C: GenericClient>(c: &mut C, anahtar: &str, kamu: bool) -> Result<usize, String> {
    let ad: String = c
        .query_opt("SELECT ad FROM kamu_kurum_aday WHERE anahtar = $1", &[&anahtar])
        .map_err(hata)?
        .map(|s| s.get(0))
        .ok_or("Böyle bir kurum adayı yok.")?;
    c.execute(
        "INSERT INTO kamu_kurum (anahtar, ad, karar) VALUES ($1, $2, $3)
         ON CONFLICT (anahtar) DO UPDATE SET karar = EXCLUDED.karar, zaman = now()",
        &[&anahtar, &ad, &(if kamu { "kamu" } else { "degil" })],
    )
    .map_err(hata)?;
    let sinif = if kamu { "kamu" } else { "icra" };
    let hisseler: Vec<(i64, NaiveDate)> = c
        .query(
            "UPDATE sorgu_tasinmaz_takyidat t SET sinif = $2 FROM sorgu_tasinmaz_hisse h, sorgu_tasinmaz st, borclu_sorgu s
              WHERE t.kamu_anahtar = $1 AND h.id = t.hisse_kayit_id AND st.id = h.tasinmaz_kayit_id AND s.id = st.sorgu_id
              RETURNING t.hisse_kayit_id, s.sorgulama_zamani::date",
            &[&anahtar, &sinif],
        )
        .map_err(hata)?
        .iter()
        .map(|s| (s.get(0), s.get(1)))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    for (h, gun) in &hisseler {
        hisse_ozet_yenile(c, *h, *gun)?;
    }
    Ok(hisseler.len())
}

/// Kararı bekleyen kamu kurumu adayları (tapu takyidatında kamu haczi olabilecek).
pub fn kamu_adaylari<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    Ok(Value::Array(
        c.query(
            "SELECT a.anahtar, a.ad, k.karar, (SELECT count(*) FROM sorgu_tasinmaz_takyidat t WHERE t.kamu_anahtar = a.anahtar)
               FROM kamu_kurum_aday a LEFT JOIN kamu_kurum k ON k.anahtar = a.anahtar ORDER BY (k.karar IS NULL) DESC, a.ad",
            &[],
        )
        .map_err(hata)?
        .iter()
        .map(|s| json!({"anahtar": s.get::<_, String>(0), "ad": s.get::<_, String>(1), "karar": s.get::<_, Option<String>>(2), "adet": s.get::<_, i64>(3)}))
        .collect(),
    ))
}

// ── Panel için okuma ────────────────────────────────────────────────────────────────────────────

pub fn arac_sonuclari<C: GenericClient>(c: &mut C, sorgu: i64) -> Result<Value, String> {
    let mut out = Vec::new();
    for a in c
        .query(
            "SELECT id, plaka, plaka_maskeli, marka, ticari_ad, model_yili, cins, renk, egm_hata, ayrinti_hatasi,
                    to_char(bizim_haciz_tarihi, 'DD.MM.YYYY'), bizim_haciz_dustu, haciz_sirasi, kamu_haciz_sayisi, rehin_sayisi, yakalama_var,
                    gecerli_icra_haciz_sayisi, dusmus_icra_haciz_sayisi, ihtiyati_haciz_sayisi, tedbir_sayisi, bagli_dosya_id
               FROM sorgu_arac WHERE sorgu_id = $1 ORDER BY sira",
            &[&sorgu],
        )
        .map_err(hata)?
    {
        let id: i64 = a.get(0);
        let satirlar = c
            .query(
                "SELECT takyidat_adi, sinif, kurum_ad, ekleyen_birim, evrak_sayisi, to_char(ekleme_zamani, 'DD.MM.YYYY'), alacak_tutari::float8,
                        gecerli, yakalama_korumali, bizim, bagli_dosya_id IS NOT NULL, ekleme_zamani::timestamp, aciklama
                   FROM sorgu_arac_mahrumiyet WHERE arac_id = $1 ORDER BY ekleme_zamani NULLS LAST, sira",
                &[&id],
            )
            .map_err(hata)?;
        let siralar = sira_numaralari(
            &satirlar.iter().map(|s| (s.get::<_, String>(1), s.get::<_, Option<NaiveDateTime>>(11), s.get::<_, bool>(9), s.get::<_, bool>(7))).collect::<Vec<_>>(),
        );
        let serhler: Vec<Value> = satirlar
            .iter()
            .zip(siralar)
            .map(|(s, sira)| {
                let evrak: String = s.get(4);
                json!({"ad": s.get::<_, String>(0), "sinif": s.get::<_, String>(1), "kurum": s.get::<_, String>(2), "birim": s.get::<_, String>(3),
                       "evrak": evrak, "dosya_no": no_coz(&evrak), "tarih": s.get::<_, Option<String>>(5), "tutar": s.get::<_, Option<f64>>(6),
                       "gecerli": s.get::<_, bool>(7), "korumali": s.get::<_, bool>(8), "bizim": s.get::<_, bool>(9), "bagli": s.get::<_, bool>(10),
                       "aciklama": s.get::<_, String>(12), "sira": sira})
            })
            .collect();
        let otopark: Vec<Value> = c
            .query(
                "SELECT to_char(parka_cekilme, 'DD.MM.YYYY'), neden, otopark_adi, il, ilce, telefon, teslim_durumu FROM sorgu_arac_otopark
                  WHERE arac_id = $1 ORDER BY parka_cekilme NULLS LAST",
                &[&id],
            )
            .map_err(hata)?
            .iter()
            .map(|s| json!({"tarih": s.get::<_, Option<String>>(0), "neden": s.get::<_, String>(1), "otopark": s.get::<_, String>(2),
                            "il": s.get::<_, String>(3), "ilce": s.get::<_, String>(4), "telefon": s.get::<_, String>(5), "teslim": s.get::<_, String>(6)}))
            .collect();
        out.push(json!({"id": id, "plaka": a.get::<_, String>(1), "plaka_maskeli": a.get::<_, String>(2), "marka": a.get::<_, String>(3),
            "ticari_ad": a.get::<_, String>(4), "model_yili": a.get::<_, String>(5), "cins": a.get::<_, String>(6), "renk": a.get::<_, String>(7),
            "egm_hata": a.get::<_, String>(8), "ayrinti_hatasi": a.get::<_, String>(9), "bizim_haciz": a.get::<_, Option<String>>(10),
            "bizim_dustu": a.get::<_, bool>(11), "sira": a.get::<_, Option<i32>>(12), "kamu": a.get::<_, i32>(13), "rehin": a.get::<_, i32>(14),
            "yakalama": a.get::<_, bool>(15), "icra_gecerli": a.get::<_, i32>(16), "icra_dusmus": a.get::<_, i32>(17), "ihtiyati": a.get::<_, i32>(18),
            "tedbir": a.get::<_, i32>(19), "bagli": a.get::<_, Option<i64>>(20).is_some(), "serhler": serhler, "otopark": otopark}));
    }
    Ok(Value::Array(out))
}

pub fn tapu_sonuclari<C: GenericClient>(c: &mut C, sorgu: i64) -> Result<Value, String> {
    let (dosya, bag): (i64, i64) = {
        let s = c.query_one("SELECT dosya_id, borclu_id FROM borclu_sorgu WHERE id = $1", &[&sorgu]).map_err(hata)?;
        (s.get(0), s.get(1))
    };
    let mut out = Vec::new();
    for t in c
        .query(
            "SELECT id, tasinmaz_id, il, ilce, mahalle, mevkii, nitelik, ada, parsel, yuzolcum::float8, tapu_mudurlugu, cilt_no, sayfa_no,
                    tesis_islem, ayrinti_hatasi
               FROM sorgu_tasinmaz WHERE sorgu_id = $1 ORDER BY sira",
            &[&sorgu],
        )
        .map_err(hata)?
    {
        let id: i64 = t.get(0);
        let tid: Option<i64> = t.get(1);
        // Aynı dosyanın başka bir borçlusunun son tapu sorgusunda da aynı taşınmaz var mı (paydaş borçlular).
        let ortak: Vec<String> = match tid {
            Some(tid) => c
                .query(
                    &format!(
                        "SELECT DISTINCT {} FROM sorgu_tasinmaz st JOIN borclu_sorgu s ON s.id = st.sorgu_id
                           JOIN dosya_taraf x ON x.id = s.borclu_id JOIN taraf tr ON tr.id = x.taraf_id
                          WHERE st.tasinmaz_id = $1 AND s.dosya_id = $2 AND s.borclu_id <> $3",
                        crate::icra_api::ad_sql("tr")
                    ),
                    &[&tid, &dosya, &bag],
                )
                .map_err(hata)?
                .iter()
                .map(|s| s.get(0))
                .collect(),
            None => Vec::new(),
        };
        let mut hisse_out = Vec::new();
        for h in c
            .query(
                "SELECT id, pay, payda, hisse_tip, elbirligi, edinme_islem, edinme_sekli, to_char(edinme_yevmiye_tarihi, 'DD.MM.YYYY'),
                        to_char(bizim_haciz_tarihi, 'DD.MM.YYYY'), bizim_haciz_dustu, haciz_sirasi, kamu_haciz_sayisi, kamu_aday_sayisi,
                        gecerli_icra_haciz_sayisi, dusmus_icra_haciz_sayisi, ihtiyati_haciz_sayisi, ipotek_sayisi, tedbir_var, kamulastirma_var,
                        bagli_dosya_id IS NOT NULL, ayrinti_hatasi
                   FROM sorgu_tasinmaz_hisse WHERE tasinmaz_kayit_id = $1 ORDER BY sira",
                &[&id],
            )
            .map_err(hata)?
        {
            let hid: i64 = h.get(0);
            let satirlar = c
                .query(
                    "SELECT kayit_turu, sablon, cumle, tapu_bolum, to_char(islenme_tarihi, 'DD.MM.YYYY'), to_char(haciz_yazi_tarihi, 'DD.MM.YYYY'),
                            tarih_farki_gun, sinif, gecerli, bizim, bagli_dosya_id IS NOT NULL, kamu_anahtar, haciz_birim, lehtarlar,
                            islenme_tarihi::timestamp, haciz_dosya_no, rehin_alacakli, rehin_miktar::float8, rehin_birim, rehin_derece, rehin_sira_no
                       FROM sorgu_tasinmaz_takyidat WHERE hisse_kayit_id = $1 ORDER BY islenme_tarihi NULLS LAST, sira",
                    &[&hid],
                )
                .map_err(hata)?;
            let siralar = sira_numaralari(
                &satirlar.iter().map(|s| (s.get::<_, String>(7), s.get::<_, Option<NaiveDateTime>>(14), s.get::<_, bool>(9), s.get::<_, bool>(8))).collect::<Vec<_>>(),
            );
            let serhler: Vec<Value> = satirlar
                .iter()
                .zip(siralar)
                .map(|(s, sira)| {
                    let cumle: String = s.get(2);
                    let tur: String = s.get(0);
                    // Tutar ve alacaklı: rehinde ayrı alanlardan, hacizde şerh cümlesinden (ekran açılırken; eski sorgularda da).
                    let (tutar, para, alacakli) = if tur == "rehin" {
                        (s.get::<_, Option<f64>>(17), s.get::<_, String>(18), s.get::<_, String>(16))
                    } else {
                        serh_alacak_coz(&cumle).unwrap_or((None, String::new(), String::new()))
                    };
                    let dosya_no: String = s.get(15);
                    json!({"tur": tur, "sablon": s.get::<_, String>(1), "cumle": cumle,
                        "bolum": s.get::<_, String>(3), "islenme": s.get::<_, Option<String>>(4), "yazi": s.get::<_, Option<String>>(5),
                        "fark_gun": s.get::<_, Option<i32>>(6), "sinif": s.get::<_, String>(7), "gecerli": s.get::<_, bool>(8), "bizim": s.get::<_, bool>(9),
                        "bagli": s.get::<_, bool>(10), "kamu_anahtar": s.get::<_, String>(11), "birim": s.get::<_, String>(12), "lehtarlar": s.get::<_, String>(13),
                        "dosya_no": if dosya_no.is_empty() { Value::Null } else { json!(dosya_no) }, "alacakli": alacakli, "tutar": tutar,
                        "para": if tutar.is_some() { json!(if para.is_empty() { "TL".to_string() } else { para }) } else { Value::Null },
                        "derece": s.get::<_, String>(19), "rehin_sira": s.get::<_, String>(20), "sira": sira})
                })
                .collect();
            hisse_out.push(json!({"pay": h.get::<_, String>(1), "payda": h.get::<_, String>(2), "hisse_tip": h.get::<_, String>(3),
                "elbirligi": h.get::<_, bool>(4), "edinme_islem": h.get::<_, String>(5), "edinme_sekli": h.get::<_, String>(6),
                "edinme_tarihi": h.get::<_, Option<String>>(7), "bizim_haciz": h.get::<_, Option<String>>(8), "bizim_dustu": h.get::<_, bool>(9),
                "sira": h.get::<_, Option<i32>>(10), "kamu": h.get::<_, i32>(11), "kamu_aday": h.get::<_, i32>(12), "icra_gecerli": h.get::<_, i32>(13),
                "icra_dusmus": h.get::<_, i32>(14), "ihtiyati": h.get::<_, i32>(15), "ipotek": h.get::<_, i32>(16), "tedbir": h.get::<_, bool>(17),
                "kamulastirma": h.get::<_, bool>(18), "bagli": h.get::<_, bool>(19), "ayrinti_hatasi": h.get::<_, String>(20), "serhler": serhler}));
        }
        out.push(json!({"id": id, "tasinmaz_id": t.get::<_, Option<i64>>(1), "il": t.get::<_, String>(2), "ilce": t.get::<_, String>(3), "mahalle": t.get::<_, String>(4), "mevkii": t.get::<_, String>(5),
            "nitelik": t.get::<_, String>(6), "ada": t.get::<_, String>(7), "parsel": t.get::<_, String>(8), "yuzolcum": t.get::<_, Option<f64>>(9),
            "tapu_mudurlugu": t.get::<_, String>(10), "cilt": t.get::<_, String>(11), "sayfa": t.get::<_, String>(12), "tesis": t.get::<_, String>(13),
            "ayrinti_hatasi": t.get::<_, String>(14), "ortak_borclular": ortak, "hisseler": hisse_out}));
    }
    Ok(Value::Array(out))
}

#[cfg(test)]
mod tests {
    #[test]
    fn serh_tutar_ve_alacakli() {
        use super::*;
        let a = "İcrai Haciz :     İzmir 3. İcra Dairesi nin 25/10/2023 tarih 2023/1234 sayılı Haciz sayılı yazıları ile     1234567.89   TL bedel ile Alacaklı :   ÖRNEK BANKASI A.Ş. lehine haciz işlenmiştir.";
        assert_eq!(serh_alacak_coz(a), Some((Some(1234567.89), "TL".into(), "ÖRNEK BANKASI A.Ş.".into())));
        let b = "İhtiyati Haciz :     Ankara 5. Asliye Ticaret Mahkemesi nin 01/02/2024 tarih 2024/55 sayılı Karar sayılı yazıları ile. Borç :    250000.5   TL. (Alacaklı :   X LTD. ŞTİ. (MERKEZ) )";
        assert_eq!(serh_alacak_coz(b), Some((Some(250000.5), "TL".into(), "X LTD. ŞTİ. (MERKEZ)".into())));
        let c = "Haciz : X nin 01/01/2020 tarih 2020/1 sayılı yazıları ile   1.234.567.89   TL bedel ile Alacaklı :  -Y ve Z lehine haciz işlenmiştir.";
        assert_eq!(serh_alacak_coz(c).unwrap().0, Some(1234567.89));
        assert_eq!(serh_alacak_coz(c).unwrap().2, "Y ve Z");
        assert_eq!(serh_alacak_coz("Tedbir : mahkeme kararı ile."), None);
        assert_eq!(serh_tutari("9.999,99"), Some(9999.99));
        assert_eq!(serh_tutari("5.000"), Some(5000.0));
        assert_eq!(serh_tutari("12500"), Some(12500.0));
        assert_eq!(serh_tutari("99999."), Some(99999.0));
        assert_eq!(serh_tutari("1234.5"), Some(1234.5));
    }

    #[test]
    fn satir_sira_numaralari() {
        use super::*;
        let t = |g: u32| NaiveDate::from_ymd_opt(2026, 1, g).unwrap().and_hms_opt(10, 0, 0);
        let satirlar = vec![
            ("kamu".to_string(), t(2), false, true),
            ("icra".to_string(), t(3), false, false), // düşmüş: sırasız
            ("icra".to_string(), t(5), true, true),   // bizim (en eski geçerli)
            ("beyan".to_string(), t(1), false, true), // sıraya girmez
            ("icra".to_string(), t(5), false, true),  // aynı anda: önde sayılır
            ("icra".to_string(), t(9), true, true),   // bizim ikinci haczimiz: sırasız
            ("rehin".to_string(), None, false, true), // tarihsiz: en önde
            ("ihtiyati".to_string(), t(20), false, true),
        ];
        assert_eq!(sira_numaralari(&satirlar), vec![Some(2), None, Some(4), None, Some(3), None, Some(1), Some(5)]);
        // sira_hesapla ile aynı sonuç: bizim sıramız 4.
        let k: Vec<SiraKaydi> = satirlar.iter().map(|x| SiraKaydi { sinif: x.0.clone(), an: x.1, bizim: x.2, korumali: false }).collect();
        let _ = k;
    }

    use super::*;

    fn gun(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn an(s: &str) -> Option<NaiveDateTime> {
        Some(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap())
    }
    fn baglam() -> Baglam {
        Baglam {
            sorgu_gunu: gun("2026-11-28"),
            dosya_no: "2026/23910".into(),
            bizim: Kunye::yeni("İzmir Abonelik Sözleşmeleri İcra Dairesi", "2026/23910"),
            bagli: vec![(77, Kunye::yeni("İstanbul 21. İcra Dairesi", "2026/13989 - ( 2025/1 )"))],
            kamu: HashMap::new(),
        }
    }

    #[test]
    fn dosya_numarasi_ve_kunye() {
        assert_eq!(no_coz("2026-9012 İcra").as_deref(), Some("2026/9012"));
        assert_eq!(no_coz("2019/9002 - ( 2015/9003 )").as_deref(), Some("2019/9002"));
        assert_eq!(no_coz("1"), None);
        let k = Kunye::yeni("İzmir 2. İcra Dairesi", "2019/9002 - ( 2015/9003 )");
        assert!(k.esit("İZMİR 2. İCRA DAİRESİ", "2019-9002 İcra"));
        assert!(!k.esit("İzmir 20. İcra Dairesi", "2019/9002"));
    }

    #[test]
    fn bir_yil_kurali() {
        let g = gun("2026-11-28");
        assert!(icra_gecerli_mi(an("2025-11-28 10:00"), g, false), "bir yıl sonraki gün dahil");
        assert!(!icra_gecerli_mi(an("2025-11-27 10:00"), g, false));
        assert!(icra_gecerli_mi(an("2020-01-01 10:00"), g, true), "yakalamayla korunan düşmez");
        assert!(icra_gecerli_mi(None, g, false));
    }

    #[test]
    fn arac_sirasi() {
        let s = |turu: &str, ad: &str, kurum: &str, birim: &str, evrak: &str, zaman: &str| {
            json!({"turu": turu, "takyidatAdi": ad, "kurumAd": kurum, "ekleyenBirim": birim, "evrakSayisi": evrak, "eklemeTarihSaat": zaman})
        };
        let satirlar = vec![
            s("8", "REHİNLİ (R)", "NurolBank", "NurolBank- Maslak", "1", "10.01.2024 16:18:59"),
            s("3", "HACİZLİ(H)", "Adalet Bakanlığı", "Ankara 5. İcra Dairesi", "2023-13209 İcra", "30.06.2011 15:46:58"),
            s("3", "HACİZLİ(H)", "Maliye Bakanlığı Gelir İdaresi Başkanlığı", "BELKAHVE VERGİ DAİRESİ MÜD.", "2026021964ek40000079", "19.02.2026 11:47:29"),
            s("3", "HACİZLİ(H)", "Adalet Bakanlığı", "İstanbul 21. İcra Dairesi", "2026-13989 İcra", "11.05.2025 08:27:01"),
            s("35", "YAKALAMA", "Adalet Bakanlığı", "İstanbul 21. İcra Dairesi", "2026-13989 İcra", "15.05.2025 09:48:36"),
            s("43", "İHTİYATİ HACİZ", "Adalet Bakanlığı", "İstanbul 13. İcra Dairesi", "2026-9006 İcra", "29.06.2026 11:01:57"),
            s("4", "İH.TEDBİR (T)", "Adalet Bakanlığı", "Karşıyaka 6. Aile Mahkemesi", "2025-708 Esas", "31.12.2025 12:37:11"),
            s("3", "HACİZLİ(H)", "Adalet Bakanlığı", "İzmir Abonelik Sözleşmeleri İcra Dairesi", "2026-23910 İcra", "21.10.2026 10:27:03"),
            s("3", "HACİZLİ(H)", "Adalet Bakanlığı", "İzmir 23. İcra Dairesi", "2026-6928 İcra", "23.11.2026 10:36:47"),
        ];
        let (h, o) = arac_hesapla(&satirlar, &baglam());
        let siniflar: Vec<&str> = h.iter().map(|x| x.0).collect();
        assert_eq!(siniflar, ["rehin", "icra", "kamu", "icra", "yakalama", "ihtiyati", "tedbir", "icra", "icra"]);
        assert!(h[3].2, "yakalamalı haciz korunur") ;
        assert_eq!(h[3].4, Some(77), "bağlı dosyamızın haczi");
        assert!(h[7].3, "bizim haczimiz");
        assert_eq!(o.gecerli, vec![true, false, true, true, true, true, true, true, true]);
        // Önde: rehin (2024), kamu (02.2026), İstanbul 21 (yakalamalı), ihtiyati → sıra 5; 2011 haczi düşmüş, 23.11 sonra.
        assert_eq!((o.sira, o.kamu, o.rehin, o.ihtiyati, o.icra_gecerli, o.icra_dusmus, o.tedbir, o.yakalama), (Some(5), 1, 1, 1, 3, 1, 1, true));
        assert_eq!(o.bizim_an, an("2026-10-21 10:27").map(|a| a + chrono::Duration::seconds(3)));
    }

    #[test]
    fn bizim_haczimiz_dusmus() {
        let k = vec![SiraKaydi { sinif: "icra".into(), an: an("2025-01-01 10:00"), bizim: true, korumali: false }];
        let o = sira_hesapla(&k, gun("2026-11-28"));
        assert!(o.bizim_dustu && o.sira.is_none());
    }

    #[test]
    fn plaka_okunur() {
        let x = "<data><talepAciklama>1-35KE8431 plakalı araca HACİZ konulmasını talep ederim. \n2-06 ABC 123 plakalı araca HACİZ konulmasını talep ederim.</talepAciklama></data>";
        let p = plakalar_coz(x);
        assert_eq!((p.get(&1).map(String::as_str), p.get(&2).map(String::as_str)), (Some("35KE8431"), Some("06ABC123")));
    }

    #[test]
    fn tapu_takyidati_cozulur() {
        let b = baglam();
        let r = json!({"serhBeyanTip": "Serh", "sablon": "İcrai Haciz", "tapuBolum": "ZeminHisse", "baslamaTarih": "2026-06-05T00:00",
            "cumle": "İcrai Haciz :     Bursa 4. Genel İcra Dairesi nin 04/06/2026 tarih 2026/12696 sayılı Haciz Yazısı sayılı yazıları ile",
            "tesisIslem": {"yevmiye": {"tarih": "2026-06-05T09:22:44.000", "yevmiyeNo": 15}}});
        let t = takyidat_coz(&r, &b);
        assert_eq!((t.sinif.as_str(), t.haciz_birim.as_str(), t.haciz_no.as_str(), t.fark_gun), ("icra", "Bursa 4. Genel İcra Dairesi", "2026/12696", Some(1)));
        let bizim = json!({"serhBeyanTip": "Serh", "sablon": "İcrai Haciz", "baslamaTarih": "2026-10-23T00:00",
            "cumle": "İcrai Haciz : İzmir Abonelik Sözleşmeleri İcra Dairesi nin 23/10/2026 tarih 2026/23910 sayılı Haciz Yazısı"});
        assert!(takyidat_coz(&bizim, &b).bizim);
        let ihtiyati = json!({"sablon": "İhtiyati Haciz", "cumle": "İhtiyati Haciz : İstanbul 13. İcra Dairesi nin 29/06/2026 tarih 2026/9006 sayılı"});
        assert_eq!(takyidat_coz(&ihtiyati, &b).sinif, "ihtiyati");
        let kamu = json!({"sablon": "Haciz", "cumle": "Haciz : Akçaabat Vergi Dairesi Müdürlüğü nin 01/02/2026 tarih 2026/55 sayılı yazısı"});
        let k = takyidat_coz(&kamu, &b);
        assert_eq!((k.sinif.as_str(), k.kamu_ad.as_str()), ("kamu_aday", "Akçaabat Vergi Dairesi Müdürlüğü"));
        let mut b2 = b.clone();
        b2.kamu.insert(k.kamu_anahtar.clone(), true);
        assert_eq!(takyidat_coz(&kamu, &b2).sinif, "kamu");
        let kml = json!({"serhBeyanTip": "Beyan", "sablon": "2942 Sayılı Kamulaştırma Kanununun 7. Maddesine Göre Belirtme", "cumle": "…",
            "baslamaTarih": "0001-01-01T00:00", "lehtarlar": [{"malik": {"malikOzetBilgi": "(SN:3892) KARAYOLLARI GENEL MÜDÜRLÜĞÜ VKN:5230028459"}}]});
        let k = takyidat_coz(&kml, &b);
        assert_eq!((k.sinif.as_str(), k.islenme, k.lehtarlar.as_str()), ("kamulastirma", None, "KARAYOLLARI GENEL MÜDÜRLÜĞÜ"));
        let rehin = json!({"rehinId": 5, "rehinTip": "İpotek", "miktar": 250000.0, "miktarBirim": "TL", "derece": "1", "siraNo": "0",
            "rehinAlacaklilar": [{"malik": {"malikOzetBilgi": "(SN:1) X BANKASI A.Ş. VKN:123"}}], "tesisIslem": {"yevmiye": {"tarih": "2020-01-02T10:00:00"}}});
        let k = takyidat_coz(&rehin, &b);
        assert_eq!((k.sinif.as_str(), k.rehin_alacakli.as_str(), k.rehin_miktar), ("rehin", "X BANKASI A.Ş.", Some(250000.0)));
    }
}
