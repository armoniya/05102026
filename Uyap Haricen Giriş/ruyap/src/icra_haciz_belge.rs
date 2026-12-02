//! Haciz belgelerinin içeriği (29.11.2026; plan: haciz talebi takibi, 2. aşama): talep ve tensip zaptı metninden kalem
//! başına ne istendiği ve ne karar verildiği; haciz tebliğ yazısından muhataplar. Saf modül (UYAP ve veritabanı yok).
//!
//! Metin kalıpları gerçek belgelerden (8 talep, 12 tensip; UYAP'ın ürettiği sabit cümleler):
//!
//! Talep (`talepAciklama` alanı): `1-<kalem cümlesi> konulmasını, 2-<kalem cümlesi> konulmasını talep ederim.`
//! Tensip (`kararAciklama` alanı): `Dosya ve GG/AA/YYYY tarihli talep incelendi. 1-<kalem cümlesi> talebinin KABULÜNE,
//!   2-<kalem cümlesi> talebinin REDDİNE <GEREKÇE> İİK. 16. Maddesi uyarınca … karar verildi.`
//!
//! Kalem cümleleri iki belgede aynıdır:
//!   • araç      `34ABC123 plakalı araca HACİZ konul…`
//!   • taşınmaz  `<il> ilindeki, <ilçe> ilçesindeki, <mahalle> mahalle/köyündeki, <ada/parsel> numaralı parsele, haciz konul…`
//!   • banka     `<BANKA 1>,<BANKA 2> nın <hesap türleri> hesap türlerine, … 89/1 haciz ihbarnamesi gönderilmesi…`
//!   • maaş      `<İŞVEREN> ' de Çalışan Özel durumuna göre maaşının 1/4 üne, …(Adres:…) haciz konul…`
//!     ("Çalışan Özel": borçlunun SGK sorgusundaki çalışma durumu; kamu çalışanında "Kamu" geçer)
//!   • posta çeki `… sorgusu sonucu gelen Posta Çeki hesabına haciz konulması için yazı yazılma…`
//!   • SGK       `UYAP – SGK Haciz entegrasyonu sorgu sonucu gelen … hak ve alacaklarına haciz konul…`
//!   • alacak    `Alacaklı olduğu dosyalar sorgusu sonucu gelen <daire> <dosya no> … haciz konul…`
//!
//! Tensipte kalem başına karar okunduğu için "kısmen kabul" çözülür ve tensip, talebe talep tarihiyle de bağlanabilir.
//! Serbest metinli tensipte (şablonsuz) kalem yoktur; yalnız genel karar anahtar sözcükten çıkar, emin olunamazsa boş.
//!
//! İşlem evrakları (29.11.2026, ikinci parça; kalıplar gerçek belgelerden):
//!   • şerh yazısı ([`serh_yazisi_coz`]; UDF veri alanları): tapu müdürlüğüne giden yazıdaki parsel tablosu;
//!   • müzekkere ([`muzekkere_coz`]; "Haciz Karar Yazısı" ve "İcra Dairesi Genel Yazı"): konusu (maaş / posta çeki) ve
//!     muhatabı; tür adından tanınmayan genel yazı böyle kesinleşir;
//!   • alacak haczi ([`alacak_haczi_coz`]) ve SGK haciz raporu ([`sgk_haczi_coz`]): UYAP'ın kendi PDF'leri; metin
//!     `pdf_metin` ile çıkarılır (SGK raporunda Türkçe harfler yazı tipi tablosundadır; kaba okuyucu onları kaybeder).

use std::sync::OnceLock;

use chrono::{NaiveDate, NaiveDateTime};
use regex::Regex;
use serde_json::{json, Value};

use crate::icra_tebligat::tr_kucuk;

fn re(hucre: &'static OnceLock<Regex>, desen: &str) -> &'static Regex {
    hucre.get_or_init(|| Regex::new(desen).expect("geçerli desen"))
}

/// Talep / tensip metnindeki bir kalem cümlesi ve içinden okunanlar.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KalemCumlesi {
    /// arac | tasinmaz | banka | maas | alacak | sgk | posta_ceki | tasinir | ihbarname_89_2 | para_istem | diger.
    pub kalem: &'static str,
    /// Araç: plaka (boşluksuz).
    pub plaka: String,
    /// Taşınmaz: il, ilçe, mahalle / köy, "ada/parsel".
    pub il: String,
    pub ilce: String,
    pub mahalle: String,
    pub parsel: String,
    /// Banka: 89/1 gönderilecek bankalar (talepte yazıldığı gibi).
    pub bankalar: Vec<String>,
    /// Maaş: işveren, adresi ve borçlunun çalışma durumu ("Çalışan Özel" …; SGK sorgusundan gelir).
    pub isveren: String,
    pub adres: String,
    pub calisma_durumu: String,
    /// Alacak: haczedilen dosya ("<daire> - <dosya no>"). SGK: sorgudan gelen kayıt ("… İşyeri (Tescil)" gibi).
    pub hedef: String,
    /// Cümlenin kendisi (madde numarası ve "konulmasını / talebinin" eki atılmış).
    pub metin: String,
}

/// Kalem kodunu sabit dizgiye çevirir (kayıttan okurken); bilinmeyen kod `diger`.
pub fn kalem_sabiti(kod: &str) -> &'static str {
    const KODLAR: [&str; 12] = ["arac", "tasinmaz", "banka", "maas", "alacak", "sgk", "posta_ceki", "tasinir", "ihbarname_89_2", "para_istem", "genel", "diger"];
    KODLAR.iter().copied().find(|k| *k == kod).unwrap_or("diger")
}

fn metin_al(v: &Value, ad: &str) -> String {
    v.get(ad).and_then(Value::as_str).unwrap_or("").to_string()
}

fn gun_al(v: &Value, ad: &str) -> Option<NaiveDate> {
    v.get(ad).and_then(Value::as_str).and_then(|g| NaiveDate::parse_from_str(g, "%Y-%m-%d").ok())
}

impl KalemCumlesi {
    /// Maaş kalemi kamu işverene mi (çalışma durumunda "kamu" geçer): yazı KEP ile gider, tebligat beklenmez.
    pub fn kamu_mu(&self) -> bool {
        tr_kucuk(&self.calisma_durumu).contains("kamu")
    }

    /// Kısa gösterim: araçta plaka; taşınmazda "il / ilçe / mahalle / parsel"; bankada banka adları; maaşta işveren.
    /// Öteki kalemlerde boş (cümlenin kendisi `metin`dedir).
    pub fn konular(&self) -> Vec<String> {
        match self.kalem {
            "arac" if !self.plaka.is_empty() => vec![self.plaka.clone()],
            "tasinmaz" => vec![[&self.il, &self.ilce, &self.mahalle, &self.parsel].iter().filter(|x| !x.is_empty()).map(|x| x.as_str()).collect::<Vec<_>>().join(" / ")],
            "banka" | "ihbarname_89_2" => self.bankalar.clone(),
            "maas" if !self.isveren.is_empty() => vec![self.isveren.clone()],
            "alacak" | "sgk" if !self.hedef.is_empty() => vec![self.hedef.clone()],
            _ => Vec::new(),
        }
    }

    /// Taşınmaz kaleminin karşılaştırma anahtarı (şerh yazısındaki parsel satırıyla eşleştirmek için). Talepte parsel
    /// "ada/parsel" ya da yalnız parsel olarak yazılır.
    pub fn tasinmaz_anahtari(&self) -> Option<String> {
        if self.kalem != "tasinmaz" || self.parsel.trim().is_empty() {
            return None;
        }
        let (ada, parsel) = match self.parsel.rsplit_once('/') {
            Some((a, p)) => (a, p),
            None => ("", self.parsel.as_str()),
        };
        Some(tasinmaz_anahtari(&self.il, &self.ilce, &self.mahalle, ada, parsel))
    }

    pub fn json(&self) -> Value {
        json!({"kalem": self.kalem, "plaka": self.plaka, "il": self.il, "ilce": self.ilce, "mahalle": self.mahalle, "parsel": self.parsel,
               "bankalar": self.bankalar, "isveren": self.isveren, "adres": self.adres, "calisma_durumu": self.calisma_durumu, "hedef": self.hedef,
               "metin": self.metin})
    }

    pub fn jsondan(v: &Value) -> Self {
        KalemCumlesi {
            kalem: kalem_sabiti(v.get("kalem").and_then(Value::as_str).unwrap_or("")),
            plaka: metin_al(v, "plaka"),
            il: metin_al(v, "il"),
            ilce: metin_al(v, "ilce"),
            mahalle: metin_al(v, "mahalle"),
            parsel: metin_al(v, "parsel"),
            bankalar: v.get("bankalar").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default(),
            isveren: metin_al(v, "isveren"),
            adres: metin_al(v, "adres"),
            calisma_durumu: metin_al(v, "calisma_durumu"),
            hedef: metin_al(v, "hedef"),
            metin: metin_al(v, "metin"),
        }
    }
}

/// Kalem cümlesini tanır ve ayrıntısını çıkarır. Tanınmayan cümle `diger` (metni korunur).
pub fn kalem_cumlesi(cumle: &str) -> KalemCumlesi {
    static ARAC: OnceLock<Regex> = OnceLock::new();
    static TASINMAZ: OnceLock<Regex> = OnceLock::new();
    static MAAS: OnceLock<Regex> = OnceLock::new();
    static ADRES: OnceLock<Regex> = OnceLock::new();
    static SGK: OnceLock<Regex> = OnceLock::new();
    static ALACAK: OnceLock<Regex> = OnceLock::new();
    let metin = cumle.split_whitespace().collect::<Vec<_>>().join(" ");
    let k = tr_kucuk(&metin);
    let mut c = KalemCumlesi { metin: metin.clone(), ..Default::default() };
    if let Some(m) = re(&ARAC, r"(?s)^(.*?)\s+plakalı\s+arac").captures(&metin) {
        c.kalem = "arac";
        c.plaka = m[1].split_whitespace().collect::<String>().to_uppercase();
    } else if let Some(m) = re(&TASINMAZ, r"(?s)^(.*?)\s+ilindeki,\s*(.*?)\s+ilçesindeki,\s*(.*?)\s+mahalle/köyündeki,\s*(.*?)\s+numaralı parsel").captures(&metin) {
        c.kalem = "tasinmaz";
        (c.il, c.ilce, c.mahalle, c.parsel) = (m[1].trim().into(), m[2].trim().into(), m[3].trim().into(), m[4].trim().into());
    } else if k.contains("haciz ihbarnamesi") && k.contains("hesap turlerine") {
        c.kalem = if k.contains("89/2") { "ihbarname_89_2" } else { "banka" };
        // Banka adları " nın " ekinden öncedir; virgülle ayrılır (banka adında virgül olmaz).
        if let Some((adlar, _)) = metin.split_once(" nın ").or_else(|| metin.split_once(" nin ")) {
            c.bankalar = adlar.split(',').map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).collect();
        }
    } else if k.contains("maasinin") {
        c.kalem = "maas";
        if let Some(m) = re(&MAAS, r"(?s)^(.*?)\s*['’]\s*d[ea]\s+(.*?)\s*durumuna göre").captures(&metin) {
            c.isveren = m[1].trim().to_string();
            c.calisma_durumu = m[2].trim().to_string();
        }
        if let Some(m) = re(&ADRES, r"(?s)\(\s*Adres\s*:\s*(.*?)\s*\)\s*haciz").captures(&metin) {
            c.adres = m[1].trim().to_string();
        }
    } else if k.contains("posta ceki hesab") {
        c.kalem = "posta_ceki";
    } else if k.contains("sgk haciz entegrasyonu") {
        c.kalem = "sgk";
        // "… sorgu sonucu gelen <kayıt> hak ve alacaklarına haciz"
        if let Some(m) = re(&SGK, r"(?s)sonucu gelen\s+(.*?)\s+hak ve alacak").captures(&metin) {
            c.hedef = m[1].trim().to_string();
        }
    } else if k.contains("oldugu dosyalar sorgusu") {
        c.kalem = "alacak";
        // "… sorgusu sonucu gelen <daire> <YYYY/NNN> İcra Dosyası haciz"
        if let Some(m) = re(&ALACAK, r"(?s)sonucu gelen\s+(.*?)\s+(\d{4}/\d{1,7})").captures(&metin) {
            c.hedef = format!("{} - {}", m[1].trim(), &m[2]);
        }
    } else if k.contains("hacizli hesaptaki") && k.contains("paranin isten") {
        c.kalem = "para_istem";
    } else if k.contains("89/2") {
        c.kalem = "ihbarname_89_2";
    } else if k.contains("tasinir") {
        c.kalem = "tasinir";
    } else {
        c.kalem = "diger";
    }
    c
}

/// `metin` içinde `n`. maddenin işareti ("n-"): (işaretin başı, içeriğin başı). İlk madde metnin başındadır; sonrakiler
/// VİRGÜLDEN sonra gelir ("konulmasını, 2-…", "KABULÜNE, 2-…"). Virgül şartı cümlenin içindeki "89/1", "1/4", tarih ve
/// adresteki "2-4 SK." gibi yazımların madde sanılmasını önler.
fn madde_isareti(metin: &str, n: usize) -> Option<(usize, usize)> {
    let isaret = format!("{n}-");
    if n == 1 {
        let bas = metin.len() - metin.trim_start().len();
        return metin[bas..].starts_with(&isaret).then_some((bas, bas + isaret.len()));
    }
    metin.match_indices(&isaret).find_map(|(i, _)| {
        let once = metin[..i].trim_end();
        once.ends_with(',').then(|| (once.len() - 1, i + isaret.len()))
    })
}

/// Metni maddelere böler: "1-… , 2-… , 3-…". Numara sırayla aranır; numara yoksa metin tek maddedir.
fn maddelere_bol(metin: &str) -> Vec<&str> {
    let mut parcalar: Vec<&str> = Vec::new();
    let Some((_, mut icerik)) = madde_isareti(metin, 1) else { return vec![metin] };
    for n in 2.. {
        match madde_isareti(&metin[icerik..], n) {
            Some((bas, sonraki)) => {
                parcalar.push(&metin[icerik..icerik + bas]);
                icerik += sonraki;
            }
            None => break,
        }
    }
    parcalar.push(&metin[icerik..]);
    parcalar
}

/// Talebin içeriği.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TalepIcerigi {
    pub kalemler: Vec<KalemCumlesi>,
}

/// `talepAciklama` alanını çözer.
pub fn talep_coz(talep_aciklama: &str) -> TalepIcerigi {
    static SON: OnceLock<Regex> = OnceLock::new();
    let govde = re(&SON, r"(?s)\s*talep ederim\.?\s*$").replace(talep_aciklama.trim(), "").into_owned();
    let kalemler = maddelere_bol(&govde).into_iter().map(|m| m.trim().trim_end_matches(',').trim()).filter(|m| !m.is_empty()).map(kalem_cumlesi).collect();
    TalepIcerigi { kalemler }
}

impl TalepIcerigi {
    pub fn json(&self) -> Value {
        json!({"kalemler": self.kalemler.iter().map(KalemCumlesi::json).collect::<Vec<_>>()})
    }

    pub fn jsondan(v: &Value) -> Self {
        TalepIcerigi { kalemler: v.get("kalemler").and_then(Value::as_array).map(|a| a.iter().map(KalemCumlesi::jsondan).collect()).unwrap_or_default() }
    }
}

/// Tensipte bir kalemin kararı.
#[derive(Debug, Clone, PartialEq)]
pub struct KalemKarari {
    pub kalem: KalemCumlesi,
    /// kabul | ret.
    pub karar: &'static str,
    /// Ret gerekçesi (memurun yazdığı metin); kabulde boş.
    pub gerekce: String,
}

/// Tensip zaptının içeriği.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TensipIcerigi {
    /// "Dosya ve GG/AA/YYYY tarihli talep incelendi": kararın ilişkin olduğu talebin günü.
    pub talep_gunu: Option<NaiveDate>,
    /// Kalem başına karar (şablonlu tensip). Serbest metinli tensipte boş.
    pub kararlar: Vec<KalemKarari>,
    /// Bütünün kararı: kalemlerden (hepsi kabul → kabul, hepsi ret → ret, karışık → kismen); kalem yoksa metindeki
    /// açık ifadeden; emin olunamazsa `None`.
    pub karar: Option<&'static str>,
}

fn karar_sabiti(k: &str) -> Option<&'static str> {
    ["kabul", "ret", "kismen"].into_iter().find(|x| *x == k)
}

impl TensipIcerigi {
    pub fn json(&self) -> Value {
        json!({
            "talep_gunu": self.talep_gunu.map(|g| g.format("%Y-%m-%d").to_string()),
            "karar": self.karar,
            "kararlar": self.kararlar.iter().map(|k| json!({"kalem": k.kalem.json(), "karar": k.karar, "gerekce": k.gerekce})).collect::<Vec<_>>(),
        })
    }

    pub fn jsondan(v: &Value) -> Self {
        TensipIcerigi {
            talep_gunu: gun_al(v, "talep_gunu"),
            karar: v.get("karar").and_then(Value::as_str).and_then(karar_sabiti),
            kararlar: v
                .get("kararlar")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|k| {
                            Some(KalemKarari { kalem: KalemCumlesi::jsondan(k.get("kalem")?), karar: karar_sabiti(k.get("karar")?.as_str()?)?, gerekce: metin_al(k, "gerekce") })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Bu tensibin `kalem` türündeki maddeleri için karar: hepsi kabul → kabul, hepsi ret → ret (ilk gerekçeyle), karışık
    /// → kismen (ör. beş parselin üçü kabul). Tensip bu kalemi anmıyorsa `None`.
    pub fn kalem_karari(&self, kalem: &str) -> Option<(&'static str, String)> {
        let ilgili: Vec<&KalemKarari> = self.kararlar.iter().filter(|k| k.kalem.kalem == kalem).collect();
        if ilgili.is_empty() {
            return None;
        }
        let gerekce = ilgili.iter().find(|k| k.karar == "ret").map(|k| k.gerekce.clone()).unwrap_or_default();
        Some(if ilgili.iter().all(|k| k.karar == "kabul") {
            ("kabul", String::new())
        } else if ilgili.iter().all(|k| k.karar == "ret") {
            ("ret", gerekce)
        } else {
            ("kismen", gerekce)
        })
    }
}

/// `kararAciklama` alanını (serbest metinli tensipte belgenin metnini) çözer.
pub fn tensip_coz(karar_aciklama: &str) -> TensipIcerigi {
    static GUN: OnceLock<Regex> = OnceLock::new();
    static KARAR: OnceLock<Regex> = OnceLock::new();
    static IIK: OnceLock<Regex> = OnceLock::new();
    let metin = karar_aciklama.split_whitespace().collect::<Vec<_>>().join(" ");
    let talep_gunu = re(&GUN, r"(\d{2})[/.](\d{2})[/.](\d{4})\s+tarihli\s+talep")
        .captures(&metin)
        .and_then(|m| NaiveDate::from_ymd_opt(m[3].parse().ok()?, m[2].parse().ok()?, m[1].parse().ok()?));
    // Gövde: "incelendi." ile "İİK. 16. Maddesi uyarınca" arası.
    let bas = metin.find("incelendi.").map_or(0, |i| i + "incelendi.".len());
    let son = re(&IIK, r"İİK\.?\s*\d+\.?\s*[Mm]adde").find_at(&metin, bas).map_or(metin.len(), |m| m.start());
    let govde = &metin[bas..son];
    let temizle = |g: &str| g.trim().trim_end_matches(',').trim().trim_end_matches('.').trim().to_string();
    let mut kararlar: Vec<KalemKarari> = Vec::new();
    let mut onceki_son = 0usize;
    for (j, m) in re(&KARAR, r"talebinin\s+(KABULÜNE|REDDİNE|kabulüne|reddine|Kabulüne|Reddine)").captures_iter(govde).enumerate() {
        let tum = m.get(0).unwrap();
        // Önceki karar ile bu "talebinin" arası: (önceki ret ise gerekçesi) + ", N-" + bu kalemin cümlesi.
        let ham = &govde[onceki_son..tum.start()];
        let (oncesi, konu) = match madde_isareti(ham, j + 1) {
            Some((isaret, icerik)) => (&ham[..isaret], &ham[icerik..]),
            None => ("", ham),
        };
        if let Some(onceki) = kararlar.last_mut().filter(|k| k.karar == "ret") {
            onceki.gerekce = temizle(oncesi);
        }
        let ret = tr_kucuk(&m[1]).starts_with("red");
        kararlar.push(KalemKarari { kalem: kalem_cumlesi(konu.trim().trim_start_matches(',').trim()), karar: if ret { "ret" } else { "kabul" }, gerekce: String::new() });
        onceki_son = tum.end();
    }
    // Son kararın gerekçesi gövdenin kalanıdır.
    if let Some(sonuncu) = kararlar.last_mut().filter(|k| k.karar == "ret") {
        sonuncu.gerekce = temizle(&govde[onceki_son..]);
    }
    let karar = if kararlar.is_empty() {
        // Serbest metin: yalnız açık ifadeler.
        let k = tr_kucuk(&metin);
        let ret = k.contains("reddi gerek") || k.contains("reddine") || k.contains("talebin reddi");
        let kabul = k.contains("kabulune") || k.contains("kabulu gerek");
        match (kabul, ret) {
            (true, false) => Some("kabul"),
            (false, true) => Some("ret"),
            _ => None,
        }
    } else if kararlar.iter().all(|x| x.karar == "kabul") {
        Some("kabul")
    } else if kararlar.iter().all(|x| x.karar == "ret") {
        Some("ret")
    } else {
        Some("kismen")
    };
    TensipIcerigi { talep_gunu, kararlar, karar }
}

/// Haciz tebliğ yazısının (89/1) içeriği: muhataplar ve haciz günü.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HacizYazisi {
    /// Üçüncü şahıslar (bankalar; posta çekinde PTT).
    pub muhataplar: Vec<String>,
    pub haciz_gunu: Option<NaiveDate>,
}

impl HacizYazisi {
    pub fn json(&self) -> Value {
        json!({"muhataplar": self.muhataplar, "haciz_gunu": self.haciz_gunu.map(|g| g.format("%Y-%m-%d").to_string())})
    }

    pub fn jsondan(v: &Value) -> Self {
        HacizYazisi {
            muhataplar: v.get("muhataplar").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default(),
            haciz_gunu: gun_al(v, "haciz_gunu"),
        }
    }
}

/// "İcra Daireleri Haciz Tebliğ Yazısı" / "… Banka Haciz Yazısı" (UDF alanları: `ucuncuSahisAdiSoyadi`, `hacizTarihi`).
pub fn haciz_yazisi_coz(u: &crate::udf_oku::Udf) -> HacizYazisi {
    static GUN: OnceLock<Regex> = OnceLock::new();
    let mut muhataplar: Vec<String> = Vec::new();
    for ad in u.alan_hepsi("ucuncuSahisAdiSoyadi") {
        let ad = ad.split_whitespace().collect::<Vec<_>>().join(" ");
        if !ad.is_empty() && !muhataplar.contains(&ad) {
            muhataplar.push(ad);
        }
    }
    let haciz_gunu = u
        .alan("hacizTarihi")
        .and_then(|t| re(&GUN, r"(\d{2})[/.](\d{2})[/.](\d{4})").captures(t))
        .and_then(|m| NaiveDate::from_ymd_opt(m[3].parse().ok()?, m[2].parse().ok()?, m[1].parse().ok()?));
    HacizYazisi { muhataplar, haciz_gunu }
}

/// Araç mahrumiyet evrakı ("Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı"; UYAP - TNB entegrasyonu). Ekleme ile kaldırma
/// AYNI evrak türüdür; yalnız metinden ayrılır: "… mahrumiyet eklenmiştir" / "… konulan mahrumiyet kaldırılmıştır".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mahrumiyet {
    /// ekleme | kaldirma | belirsiz.
    pub islem: &'static str,
    pub plakalar: Vec<String>,
    /// İşlem zamanı ("Tarih : GG/AA/YYYY SS:DD").
    pub zaman: Option<NaiveDateTime>,
}

/// Boşluk ve noktalama atılmış, küçük harfli iskelet: PDF metninde sözcükler bitişik ya da bölünmüş gelebilir.
fn bitisik(metin: &str) -> String {
    tr_kucuk(metin).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Mahrumiyet evrakının metnini çözer (`icra_tebligat::pdf_govde_metni` çıktısı).
pub fn mahrumiyet_coz(metin: &str) -> Mahrumiyet {
    static PLAKA: OnceLock<Regex> = OnceLock::new();
    static ZAMAN: OnceLock<Regex> = OnceLock::new();
    let k = bitisik(metin);
    let islem = if k.contains("mahrumiyetkaldirilmistir") || k.contains("kaldirilmistir") {
        "kaldirma"
    } else if k.contains("mahrumiyeteklenmistir") || k.contains("eklenmistir") {
        "ekleme"
    } else {
        "belirsiz"
    };
    // Plaka: il kodu (01–81) + 1–3 harf + 2–4 rakam; arada boşluk olabilir. PDF metninde komşu sözcüğe bitişik
    // gelebildiği için sözcük sınırı aranmaz; yalnız öncesinde rakam olmamalı (tarih, dosya no parçası sanılmasın).
    let mut plakalar: Vec<String> = Vec::new();
    let buyuk = metin.to_uppercase();
    for m in re(&PLAKA, r"(?:^|[^0-9])((?:0[1-9]|[1-7][0-9]|8[01])\s?[A-Z]{1,3}\s?[0-9]{2,4})(?:[^0-9]|$)").captures_iter(&buyuk) {
        let p: String = m[1].split_whitespace().collect();
        if !plakalar.contains(&p) {
            plakalar.push(p);
        }
    }
    let zaman = re(&ZAMAN, r"(\d{2})/(\d{2})/(\d{4})\s+(\d{2}):(\d{2})").captures(metin).and_then(|m| {
        NaiveDate::from_ymd_opt(m[3].parse().ok()?, m[2].parse().ok()?, m[1].parse().ok()?)?.and_hms_opt(m[4].parse().ok()?, m[5].parse().ok()?, 0)
    });
    Mahrumiyet { islem, plakalar, zaman }
}

impl Mahrumiyet {
    pub fn json(&self) -> Value {
        json!({"islem": self.islem, "plakalar": self.plakalar, "zaman": self.zaman.map(|z| z.format("%Y-%m-%dT%H:%M:%S").to_string())})
    }

    pub fn jsondan(v: &Value) -> Self {
        Mahrumiyet {
            islem: ["ekleme", "kaldirma"].into_iter().find(|x| Some(*x) == v.get("islem").and_then(Value::as_str)).unwrap_or("belirsiz"),
            plakalar: v.get("plakalar").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default(),
            zaman: v.get("zaman").and_then(Value::as_str).and_then(|z| NaiveDateTime::parse_from_str(z, "%Y-%m-%dT%H:%M:%S").ok()),
        }
    }
}

/// Tapu müdürlüğünün şerh ekleme cevabı ("Taşınmaz Şerh Ekleme Cevap Evrakı"): "… İcrai Haciz … işlemi yukarıdaki tarih
/// ve yevmiye numarası ile yapılmıştır."
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TapuCevabi {
    /// İşlem yapıldı mı; metinden anlaşılamıyorsa `None`.
    pub yapildi: Option<bool>,
    pub yevmiye: String,
    pub gun: Option<NaiveDate>,
    /// Cevaptaki tablonun taşınmazları ([`tasinmaz_anahtari`] biçiminde): cevap, parseli aynı olan talebe / yazıya
    /// bağlanır. Tablo çözülemediyse boş (bağlama sıra kuralıyla yapılır).
    pub tasinmazlar: Vec<String>,
}

/// Tapu cevabının metnini çözer. Tablo satırı (gerçek belgeden; satırlı metin): `<İL>/<İLÇE> <MAHALLE> Köyü 3716 Parsel`
/// ya da `… Köyü 116 Ada 27 Parsel` ("Mahallesi" de olabilir). İlçe ile mahalle arasında ayırıcı olmadığı için ikisi
/// birlikte alınır.
pub fn tapu_cevabi_coz(metin: &str) -> TapuCevabi {
    static YEVMIYE: OnceLock<Regex> = OnceLock::new();
    static GUN: OnceLock<Regex> = OnceLock::new();
    static SATIR: OnceLock<Regex> = OnceLock::new();
    let duz = tek_bosluk(metin);
    let mut tasinmazlar: Vec<String> = Vec::new();
    for m in re(&SATIR, r"(?:^|\s)\d*([^\s/\d][^\s/]*)\s*/\s*(.{1,80}?)\s+(?:Köyü|Mahallesi|Mah\.|Mh\.)\s+(?:(\d+)\s*Ada\s+)?(\d+)\s*Parsel").captures_iter(&duz) {
        let a = birlesik_anahtar(&m[1], &m[2], m.get(3).map_or("", |x| x.as_str()), &m[4]);
        if !tasinmazlar.contains(&a) {
            tasinmazlar.push(a);
        }
    }
    let k = bitisik(metin);
    let yapildi = if k.contains("yapilamamistir") || k.contains("yapilamadi") || k.contains("islemyapilmamistir") {
        Some(false)
    } else if k.contains("ileyapilmistir") || k.contains("islemiyapilmistir") || k.contains("yapilmistir") {
        Some(true)
    } else {
        None
    };
    let yevmiye = re(&YEVMIYE, r"(?i)yevmiye\s*no\s*:?\s*(\d+)").captures(metin).map(|m| m[1].to_string()).unwrap_or_default();
    let gun = re(&GUN, r"(\d{2})/(\d{2})/(\d{4})").captures(metin).and_then(|m| NaiveDate::from_ymd_opt(m[3].parse().ok()?, m[2].parse().ok()?, m[1].parse().ok()?));
    TapuCevabi { yapildi, yevmiye, gun, tasinmazlar }
}

impl TapuCevabi {
    pub fn json(&self) -> Value {
        json!({"yapildi": self.yapildi, "yevmiye": self.yevmiye, "gun": self.gun.map(|g| g.format("%Y-%m-%d").to_string()), "tasinmazlar": self.tasinmazlar})
    }

    pub fn jsondan(v: &Value) -> Self {
        TapuCevabi {
            yapildi: v.get("yapildi").and_then(Value::as_bool),
            yevmiye: metin_al(v, "yevmiye"),
            gun: gun_al(v, "gun"),
            tasinmazlar: v.get("tasinmazlar").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default(),
        }
    }
}

fn tek_bosluk(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn zaman_al(v: &Value, ad: &str) -> Option<NaiveDateTime> {
    v.get(ad).and_then(Value::as_str).and_then(|z| NaiveDateTime::parse_from_str(z, "%Y-%m-%dT%H:%M:%S").ok())
}

/// Metindeki ilk "GG/AA/YYYY" (ya da noktalı) tarih.
fn ilk_gun(metin: &str) -> Option<NaiveDate> {
    static GUN: OnceLock<Regex> = OnceLock::new();
    re(&GUN, r"(\d{1,2})[/.](\d{1,2})[/.](\d{4})").captures(metin).and_then(|m| NaiveDate::from_ymd_opt(m[3].parse().ok()?, m[2].parse().ok()?, m[1].parse().ok()?))
}

/// Metindeki ilk "GG/AA/YYYY SS:DD" zamanı.
fn ilk_zaman(metin: &str) -> Option<NaiveDateTime> {
    static ZAMAN: OnceLock<Regex> = OnceLock::new();
    re(&ZAMAN, r"(\d{2})/(\d{2})/(\d{4})\s+(\d{2}):(\d{2})").captures(metin).and_then(|m| {
        NaiveDate::from_ymd_opt(m[3].parse().ok()?, m[2].parse().ok()?, m[1].parse().ok()?)?.and_hms_opt(m[4].parse().ok()?, m[5].parse().ok()?, 0)
    })
}

/// Mahalle / köy adı: sondaki tür eki atılır. Tapu kaydında ad "ÖRNEK K" / "ÖRNEK M" (köy / mahalle) diye yazılır;
/// talepte ek yoktur.
fn mahalle_adi(ham: &str) -> String {
    const EKLER: [&str; 8] = ["k", "m", "mah", "mah.", "mh", "mh.", "mahallesi", "koyu"];
    let mut parcalar: Vec<&str> = ham.split_whitespace().collect();
    if parcalar.len() > 1 && EKLER.contains(&tr_kucuk(parcalar[parcalar.len() - 1]).as_str()) {
        parcalar.pop();
    }
    parcalar.join(" ")
}

/// Taşınmazın karşılaştırma anahtarı: il | ilçe + mahalle | ada | parsel. Adlar harf harf (boşluk, noktalama ve tür eki
/// yok: talepte "YENİMAHALLE", tapuda "YENİ MAHALLE K" yazılabiliyor); ilçe ile mahalle BİTİŞİKTİR (tapu cevabında ikisi
/// arasında ayırıcı yoktur: "İL/İLÇE MAHALLE Köyü 12 Ada 3 Parsel"); ada ve parsel sayı olarak (baştaki sıfırlar ve "0"
/// ada yok).
pub fn tasinmaz_anahtari(il: &str, ilce: &str, mahalle: &str, ada: &str, parsel: &str) -> String {
    birlesik_anahtar(il, &format!("{ilce} {}", mahalle_adi(mahalle)), ada, parsel)
}

/// [`tasinmaz_anahtari`]nın ilçe ile mahallesi ayrılmamış hâli.
fn birlesik_anahtar(il: &str, ilce_mahalle: &str, ada: &str, parsel: &str) -> String {
    let sayi = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>().trim_start_matches('0').to_string();
    format!("{}|{}|{}|{}", bitisik(il), bitisik(ilce_mahalle), sayi(ada), sayi(parsel))
}

/// Taşınmaz şerh ekleme yazısındaki bir parsel satırı.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsel {
    pub il: String,
    pub ilce: String,
    /// Mahalle / köy adı (tür eki atılmış).
    pub mahalle: String,
    pub ada: String,
    pub parsel: String,
    pub bagimsiz: String,
}

impl Parsel {
    /// Gösterim: "il / ilçe / mahalle / ada/parsel" (talepteki kalem konusuyla aynı biçim); bağımsız bölüm varsa sonda.
    pub fn konu(&self) -> String {
        let parsel = if self.ada.is_empty() { self.parsel.clone() } else { format!("{}/{}", self.ada, self.parsel) };
        let mut k = [&self.il, &self.ilce, &self.mahalle, &parsel].iter().filter(|x| !x.is_empty()).map(|x| x.as_str()).collect::<Vec<_>>().join(" / ");
        if !self.bagimsiz.is_empty() {
            k.push_str(&format!(" (bağımsız bölüm {})", self.bagimsiz));
        }
        k
    }

    pub fn anahtar(&self) -> String {
        tasinmaz_anahtari(&self.il, &self.ilce, &self.mahalle, &self.ada, &self.parsel)
    }
}

/// "Taşınmaz Şerh Ekleme Yazısı" (tapu müdürlüğüne; şablonlu UDF): hangi parsellere hangi şerh.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SerhYazisi {
    /// Şerhin türü ("İcrai Haciz").
    pub serh: String,
    pub gun: Option<NaiveDate>,
    pub parseller: Vec<Parsel>,
}

/// Şerh yazısını çözer. Parsel tablosu veri alanlarındadır: satır başına `ili_ilcesi` ("İL / İLÇE"), `mah_Koy`,
/// `adaNo` (boş olabilir), `parsel`, `bagimsizBolum`. Alanlar boşken de yazıldığı için satırlar sırayla eşleşir.
pub fn serh_yazisi_coz(u: &crate::udf_oku::Udf) -> SerhYazisi {
    let (il_ilce, mah, ada, parsel, bagimsiz) = (u.alan_hepsi("ili_ilcesi"), u.alan_hepsi("mah_Koy"), u.alan_hepsi("adaNo"), u.alan_hepsi("parsel"), u.alan_hepsi("bagimsizBolum"));
    let al = |v: &[&str], i: usize| v.get(i).map(|s| tek_bosluk(s)).unwrap_or_default();
    let mut parseller: Vec<Parsel> = Vec::new();
    for i in 0..il_ilce.len().max(parsel.len()) {
        let yer = al(&il_ilce, i);
        let (il, ilce) = match yer.split_once('/') {
            Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
            None => (yer.clone(), String::new()),
        };
        let p = Parsel { il, ilce, mahalle: mahalle_adi(&al(&mah, i)), ada: al(&ada, i), parsel: al(&parsel, i), bagimsiz: al(&bagimsiz, i) };
        if !p.parsel.is_empty() || !p.ada.is_empty() {
            parseller.push(p);
        }
    }
    SerhYazisi { serh: u.alan("serh").map(tek_bosluk).unwrap_or_default(), gun: u.alan("tarih").and_then(ilk_gun), parseller }
}

impl SerhYazisi {
    pub fn json(&self) -> Value {
        json!({
            "serh": self.serh, "gun": self.gun.map(|g| g.format("%Y-%m-%d").to_string()),
            "parseller": self.parseller.iter().map(|p| json!({"il": p.il, "ilce": p.ilce, "mahalle": p.mahalle, "ada": p.ada, "parsel": p.parsel, "bagimsiz": p.bagimsiz})).collect::<Vec<_>>(),
        })
    }

    pub fn jsondan(v: &Value) -> Self {
        SerhYazisi {
            serh: metin_al(v, "serh"),
            gun: gun_al(v, "gun"),
            parseller: v
                .get("parseller")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|p| Parsel { il: metin_al(p, "il"), ilce: metin_al(p, "ilce"), mahalle: metin_al(p, "mahalle"), ada: metin_al(p, "ada"), parsel: metin_al(p, "parsel"), bagimsiz: metin_al(p, "bagimsiz") })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// Haciz müzekkeresi: "Haciz Karar Yazısı" (maaş; işverene) ve "İcra Dairesi Genel Yazı" (posta çekinde PTT'ye; bazı
/// maaş yazıları). Genel yazı tür adından tanınmaz: konusu metninden anlaşılır.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Muzekkere {
    /// maas | posta_ceki | diger (haciz müzekkeresi değil ya da tanınmadı).
    pub konu: &'static str,
    /// Yazının gittiği yer (işveren, PTT müdürlüğü).
    pub muhatap: String,
    pub gun: Option<NaiveDate>,
}

/// Müzekkereyi çözer. Konu sabit cümlelerden: posta çekinde "… posta çeki hesabı olduğu …" (bu yazıda "maaş hesabı
/// hariç" de geçtiği için ÖNCE bakılır), maaşta "… almakta olduğu maaş veya ücretinin … haczine karar verilmiştir".
/// Yalnız "posta çeki hesabı" geçmesi yetmez: kesintinin dairenin posta çeki hesabına yatırılmasını isteyen bir maaş
/// yazısı posta çeki haczi değildir; böyle yazıda maaş cümlesi belirleyicidir.
/// Muhatap: şablonlu yazıda `gidecegiBirimAdi` alanı; serbest metinde başlıktaki "… ESAS" satırı ile "ALACAKLI" satırı
/// arasındaki satırlar.
pub fn muzekkere_coz(u: &crate::udf_oku::Udf) -> Muzekkere {
    let k = tr_kucuk(&tek_bosluk(&u.metin));
    let maas = k.contains("maas veya ucret") || (k.contains("maasinin") && k.contains("hacz"));
    let konu = if k.contains("posta ceki hesabi oldugu") || k.contains("posta ceki hesabinin hacz") || k.contains("posta ceki hesabina haciz") {
        "posta_ceki"
    } else if maas {
        "maas"
    } else if k.contains("posta ceki hesab") && k.contains("hacz") {
        "posta_ceki"
    } else {
        "diger"
    };
    let satirlar: Vec<&str> = u.metin.lines().collect();
    let alacakli = satirlar.iter().position(|s| tr_kucuk(s.trim_start()).starts_with("alacakli"));
    let esas = satirlar.iter().position(|s| {
        let x = tr_kucuk(s);
        x.contains("esas") && x.contains('/') && x.chars().any(|c| c.is_ascii_digit())
    });
    let alandan = ["gidecegiBirimAdi", "gidecegiBirimAdiUstBaslik"].iter().filter_map(|a| u.alan(a)).map(tek_bosluk).find(|s| !s.is_empty());
    let muhatap = alandan.unwrap_or_else(|| match (esas, alacakli) {
        (Some(b), Some(s)) if b < s => satirlar[b + 1..s].iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    });
    // Tarih: şablonlu yazıda `tarih` alanı; serbest metinde başlıkta (ALACAKLI satırından önce).
    let baslik = satirlar[..alacakli.unwrap_or(satirlar.len().min(8))].join("\n");
    let gun = u.alan("tarih").and_then(ilk_gun).or_else(|| ilk_gun(&baslik));
    Muzekkere { konu, muhatap: muhatap.chars().take(200).collect(), gun }
}

impl Muzekkere {
    pub fn json(&self) -> Value {
        json!({"konu": self.konu, "muhatap": self.muhatap, "gun": self.gun.map(|g| g.format("%Y-%m-%d").to_string())})
    }

    pub fn jsondan(v: &Value) -> Self {
        Muzekkere {
            konu: ["maas", "posta_ceki"].into_iter().find(|x| Some(*x) == v.get("konu").and_then(Value::as_str)).unwrap_or("diger"),
            muhatap: metin_al(v, "muhatap"),
            gun: gun_al(v, "gun"),
        }
    }
}

/// "Dosya Alacağına Haciz Ekleme Evrakı" (UYAP'ın PDF'i): borçlunun alacaklı olduğu dosyalardaki alacağına haciz.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AlacakHaczi {
    /// ekleme | kaldirma | belirsiz.
    pub islem: &'static str,
    /// Haczedilen alacağın dosyaları: "<daire> - <dosya no>".
    pub hedefler: Vec<String>,
    /// Haciz tutarı (kuruş).
    pub tutar: Option<i64>,
    pub zaman: Option<NaiveDateTime>,
}

/// Alacak haczi evrakının metnini çözer (satırlı ya da bitişik metin). Kalıp: "… aşağıda belirtilen dosyalardaki
/// alacakları üzerine yukarıda numarası yazılı dosyadan haciz konulmuştur."; hedef "Birim Adı - Dosya No" altında
/// "<daire> - YYYY/NNN" biçimindedir.
pub fn alacak_haczi_coz(metin: &str) -> AlacakHaczi {
    static HEDEF: OnceLock<Regex> = OnceLock::new();
    static TUTAR: OnceLock<Regex> = OnceLock::new();
    let k = bitisik(metin);
    let islem = if k.contains("kaldirilmistir") || k.contains("silinmistir") {
        "kaldirma"
    } else if k.contains("hacizkonulmustur") {
        "ekleme"
    } else {
        "belirsiz"
    };
    let mut hedefler: Vec<String> = Vec::new();
    for m in re(&HEDEF, r"([^\n:]{3,90}?(?:Dairesi|Müdürlüğü|Mahkemesi))\s*-\s*(\d{4}/\d{1,7})").captures_iter(metin) {
        let h = format!("{} - {}", tek_bosluk(&m[1]), &m[2]);
        if !hedefler.contains(&h) {
            hedefler.push(h);
        }
    }
    let tutar = re(&TUTAR, r"(\d[\d.]*,\d{2})\s*TL").captures(metin).and_then(|m| crate::banka_cevabi::tutar_coz(&m[1]));
    AlacakHaczi { islem, hedefler, tutar, zaman: ilk_zaman(metin) }
}

impl AlacakHaczi {
    pub fn json(&self) -> Value {
        json!({"islem": self.islem, "hedefler": self.hedefler, "tutar": self.tutar, "zaman": self.zaman.map(|z| z.format("%Y-%m-%dT%H:%M:%S").to_string())})
    }

    pub fn jsondan(v: &Value) -> Self {
        AlacakHaczi {
            islem: ["ekleme", "kaldirma"].into_iter().find(|x| Some(*x) == v.get("islem").and_then(Value::as_str)).unwrap_or("belirsiz"),
            hedefler: v.get("hedefler").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default(),
            tutar: v.get("tutar").and_then(Value::as_i64),
            zaman: zaman_al(v, "zaman"),
        }
    }
}

/// "SGK Haciz Ekleme Raporu" (UYAP – SGK entegrasyonu): borçlunun SGK kayıtlarına haciz.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SgkHaczi {
    /// ekleme | kaldirma | belirsiz.
    pub islem: &'static str,
    /// Haczin işlendiği SGK kaydı / kişi ("Kişi/Kurum Adı").
    pub kisi: String,
    pub haciz_gunu: Option<NaiveDate>,
    /// "Kesinti Tipi" (ör. toplam tutar üzerinden kesinti).
    pub kesinti: String,
    /// Borç tutarı (kuruş).
    pub tutar: Option<i64>,
}

/// SGK haciz raporunun metnini çözer. Karar cümlesi: "… Yukarıdaki Bilgiler Doğrultusunca Haciz Eklenmiştir."
/// Karşılaştırma harf iskeleti üzerindedir; kaba okuyucunun Türkçe harfleri düşürdüğü metne ("Eklenmitir") de dayanır.
pub fn sgk_haczi_coz(metin: &str) -> SgkHaczi {
    static EKLEME: OnceLock<Regex> = OnceLock::new();
    static KALDIRMA: OnceLock<Regex> = OnceLock::new();
    static GUN: OnceLock<Regex> = OnceLock::new();
    static KISI: OnceLock<Regex> = OnceLock::new();
    static KESINTI: OnceLock<Regex> = OnceLock::new();
    static TUTAR: OnceLock<Regex> = OnceLock::new();
    let k = bitisik(metin);
    let islem = if re(&KALDIRMA, r"hacizkaldi?ri?lmi?s?ti?r|hacizsilinmi?s?ti?r").is_match(&k) {
        "kaldirma"
    } else if re(&EKLEME, r"hacizeklenmi?s?ti?r").is_match(&k) {
        "ekleme"
    } else {
        "belirsiz"
    };
    let satir = |r: &Regex| r.captures(metin).map(|m| tek_bosluk(&m[1])).unwrap_or_default();
    SgkHaczi {
        islem,
        kisi: satir(re(&KISI, r"Kurum\s*Ad[ıi]\s*:[ \t]*([^\n]*)")).chars().take(200).collect(),
        haciz_gunu: re(&GUN, r"Haciz\s*Tarihi\s*:?\s*(\d{1,2}[/.]\d{1,2}[/.]\d{4})").captures(metin).and_then(|m| ilk_gun(&m[1])),
        kesinti: satir(re(&KESINTI, r"Kesinti\s*Tipi\s*:[ \t]*([^\n]*)")).chars().take(120).collect(),
        tutar: re(&TUTAR, r"Tutar[ıi]?\s*:[ \t]*(\d[\d.]*,\d{2})").captures(metin).and_then(|m| crate::banka_cevabi::tutar_coz(&m[1])),
    }
}

impl SgkHaczi {
    pub fn json(&self) -> Value {
        json!({"islem": self.islem, "kisi": self.kisi, "haciz_gunu": self.haciz_gunu.map(|g| g.format("%Y-%m-%d").to_string()), "kesinti": self.kesinti, "tutar": self.tutar})
    }

    pub fn jsondan(v: &Value) -> Self {
        SgkHaczi {
            islem: ["ekleme", "kaldirma"].into_iter().find(|x| Some(*x) == v.get("islem").and_then(Value::as_str)).unwrap_or("belirsiz"),
            kisi: metin_al(v, "kisi"),
            haciz_gunu: gun_al(v, "haciz_gunu"),
            kesinti: metin_al(v, "kesinti"),
            tutar: v.get("tutar").and_then(Value::as_i64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SON: &str = " İİK. 16. Maddesi uyarınca İcra Mahkemesine 7 gün içerisinde şikayet yolu açık olmak üzere karar verildi. Karar Tarihi : 28/10/2026";
    const HESAPLAR: &str = "Vadesiz TL Hesabı,Vadeli TL Hesabı (Kredili Mevduat Hesabı dahil),Altın ve Kıymetli Maden Hesabı,Yatırım Hesabı (Hisse Senedi &amp; Fon v.b. menkul kıymetler),Kiralık Kasa";

    #[test]
    fn kalem_cumleleri() {
        let c = kalem_cumlesi("34 abc 123 plakalı araca HACİZ");
        assert_eq!((c.kalem, c.plaka.as_str()), ("arac", "34ABC123"));
        let c = kalem_cumlesi("DENİZLİ ilindeki, MERKEZEFENDİ ilçesindeki, ÖRNEK MAH. mahalle/köyündeki, 123/45 numaralı parsele, haciz");
        assert_eq!((c.kalem, c.il.as_str(), c.ilce.as_str(), c.mahalle.as_str(), c.parsel.as_str()), ("tasinmaz", "DENİZLİ", "MERKEZEFENDİ", "ÖRNEK MAH.", "123/45"));
        let c = kalem_cumlesi(&format!("ÖRNEK BANKASI ANONİM ŞİRKETİ,TÜRKİYE DENEME BANKASI ANONİM ŞİRKETİ nın {HESAPLAR} hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesi"));
        assert_eq!((c.kalem, c.bankalar.clone()), ("banka", vec!["ÖRNEK BANKASI ANONİM ŞİRKETİ".to_string(), "TÜRKİYE DENEME BANKASI ANONİM ŞİRKETİ".to_string()]));
        let c = kalem_cumlesi("ÖRNEK İNŞAAT LİMİTED ŞİRKETİ ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:ÖRNEK MAH. 1 SK. NO:2 DENİZLİ ) haciz");
        assert_eq!((c.kalem, c.isveren.as_str(), c.adres.as_str()), ("maas", "ÖRNEK İNŞAAT LİMİTED ŞİRKETİ", "ÖRNEK MAH. 1 SK. NO:2 DENİZLİ"));
        assert_eq!((c.calisma_durumu.as_str(), c.kamu_mu()), ("Çalışan Özel", false));
        let c = kalem_cumlesi("ÖRNEK İL MÜDÜRLÜĞÜ ' de Çalışan Kamu durumuna göre maaşının 1/4 üne, tazminatlarının tamamına,(Adres:X) haciz");
        assert_eq!((c.isveren.as_str(), c.kamu_mu()), ("ÖRNEK İL MÜDÜRLÜĞÜ", true));
        assert_eq!(kalem_cumlesi("PTT sorgusu sonucu gelen Posta Çeki hesabına haciz konulması için yazı yazılması").kalem, "posta_ceki");
        assert_eq!(kalem_cumlesi("UYAP – SGK Haciz entegrasyonu sorgu sonucu gelen ÖRNEK KURUM (4A) hak ve alacaklarına haciz").kalem, "sgk");
        assert_eq!(kalem_cumlesi("Alacaklı olduğu dosyalar sorgusu sonucu gelen Örnek 1. İcra Dairesi 2025/123 İcra Dosyasına haciz").kalem, "alacak");
        assert_eq!(kalem_cumlesi("ÖRNEK KİŞİ adına kayıtlı hacizli hesaptaki( ÖRNEK BANKASI ANONİM ŞİRKETİ, 01.02.2026) paranın istenilmesi").kalem, "para_istem");
        let c = kalem_cumlesi("  Tanınmayan   bir   istek ");
        assert_eq!((c.kalem, c.metin.as_str()), ("diger", "Tanınmayan bir istek"));
    }

    #[test]
    fn talep() {
        // Tek kalem; çok kalem (madde numaraları); cümle içindeki "89/1" ve "1/4" bölmez.
        let t = talep_coz("1-34ABC123 plakalı araca HACİZ konulmasını talep ederim. ");
        assert_eq!(t.kalemler.iter().map(|k| (k.kalem, k.plaka.as_str())).collect::<Vec<_>>(), vec![("arac", "34ABC123")]);
        let t = talep_coz("1-34ABC123 plakalı araca HACİZ konulmasını, 2-20XY456 plakalı araca HACİZ konulmasını, 3-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 10/2 numaralı parsele, haciz konulmasını talep ederim.");
        assert_eq!(t.kalemler.iter().map(|k| (k.kalem, k.plaka.as_str(), k.parsel.as_str())).collect::<Vec<_>>(),
                   vec![("arac", "34ABC123", ""), ("arac", "20XY456", ""), ("tasinmaz", "", "10/2")]);
        let t = talep_coz(&format!(
            "1-ÖRNEK BANKASI ANONİM ŞİRKETİ nın {HESAPLAR} hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesini, \
             2-ÖRNEK LTD. ŞTİ. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:X MAH. 2-4 SK.) haciz konulmasını talep ederim."
        ));
        assert_eq!(t.kalemler.iter().map(|k| k.kalem).collect::<Vec<_>>(), vec!["banka", "maas"]);
        assert_eq!((t.kalemler[0].bankalar.len(), t.kalemler[1].isveren.as_str(), t.kalemler[1].adres.as_str()), (1, "ÖRNEK LTD. ŞTİ.", "X MAH. 2-4 SK."));
        assert!(talep_coz("").kalemler.is_empty());
        // Adresteki "3-5 SK." ve tarih madde işareti sanılmaz (virgülden sonra değil).
        let t = talep_coz("1-34ABC123 plakalı araca HACİZ konulmasını, 2-ÖRNEK A.Ş. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:Y MAH. 3-5 SK. NO:4-6) haciz konulmasını talep ederim.");
        assert_eq!(t.kalemler.iter().map(|k| k.kalem).collect::<Vec<_>>(), vec!["arac", "maas"]);
        assert_eq!(t.kalemler[1].adres, "Y MAH. 3-5 SK. NO:4-6");
        // Numarasız tek cümle de okunur.
        assert_eq!(talep_coz("34ABC123 plakalı araca HACİZ konulmasını talep ederim.").kalemler[0].plaka, "34ABC123");
    }

    #[test]
    fn tensip() {
        // Tek kalem kabul.
        let t = tensip_coz(&format!("Dosya ve 27/10/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin KABULÜNE{SON}"));
        assert_eq!(t.talep_gunu, NaiveDate::from_ymd_opt(2026, 10, 27));
        assert_eq!((t.karar, t.kararlar.len(), t.kararlar[0].kalem.kalem, t.kararlar[0].kalem.plaka.as_str(), t.kararlar[0].karar), (Some("kabul"), 1, "arac", "34ABC123", "kabul"));
        // Çok parsel: her biri ayrı karar.
        let parsel = |n: u32| format!("{n}-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 10/{n} numaralı parsele, haciz konulması talebinin KABULÜNE");
        let t = tensip_coz(&format!("Dosya ve 27/10/2026 tarihli talep incelendi. {}, {}, {}{SON}", parsel(1), parsel(2), parsel(3)));
        assert_eq!(t.kararlar.iter().map(|k| (k.kalem.kalem, k.kalem.parsel.as_str(), k.karar)).collect::<Vec<_>>(),
                   vec![("tasinmaz", "10/1", "kabul"), ("tasinmaz", "10/2", "kabul"), ("tasinmaz", "10/3", "kabul")]);
        // Ret: gerekçe "REDDİNE" ile "İİK" arasındadır.
        let t = tensip_coz(&format!(
            "Dosya ve 30/05/2025 tarihli talep incelendi. 1-ÖRNEK BANKASI ANONİM ŞİRKETİ nın {HESAPLAR} hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesi talebinin REDDİNE BORÇLU ŞİRKET HAKKINDA KONKORDATO TEDBİRİ BULUNDUĞUNDAN TALEBİN REDDİNE KARAR VERİLDİ.{SON}"
        ));
        assert_eq!((t.karar, t.kararlar.len()), (Some("ret"), 1));
        assert_eq!((t.kararlar[0].kalem.kalem, t.kararlar[0].karar, t.kararlar[0].gerekce.as_str()),
                   ("banka", "ret", "BORÇLU ŞİRKET HAKKINDA KONKORDATO TEDBİRİ BULUNDUĞUNDAN TALEBİN REDDİNE KARAR VERİLDİ"));
        // Kısmen: araç kabul, maaş ret (gerekçeli), taşınmaz kabul.
        let t = tensip_coz(&format!(
            "Dosya ve 01/06/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin KABULÜNE, \
             2-ÖRNEK A.Ş. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:X) haciz konulması talebinin REDDİNE BORÇLU İŞTEN AYRILMIŞTIR, \
             3-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 5/6 numaralı parsele, haciz konulması talebinin KABULÜNE{SON}"
        ));
        assert_eq!(t.karar, Some("kismen"));
        assert_eq!(t.kararlar.iter().map(|k| (k.kalem.kalem, k.karar, k.gerekce.as_str())).collect::<Vec<_>>(),
                   vec![("arac", "kabul", ""), ("maas", "ret", "BORÇLU İŞTEN AYRILMIŞTIR"), ("tasinmaz", "kabul", "")]);
        assert_eq!(t.kararlar[2].kalem.parsel, "5/6");
        // Serbest metinli tensip: kalem yok; yalnız açık ifade.
        let t = tensip_coz("T.C. ÖRNEK 1. İCRA DAİRESİ 2026/1 ESAS KARAR Talebi ve dosya incelendi. Talep ve içeriği yargılamayı gerektirdiğinden dosyamızca bu hususta bir karar verilemediği , içerik yönünden reddi gerekmiştir. İİK. 16. Maddesi uyarınca karar verildi.");
        assert_eq!((t.talep_gunu, t.kararlar.len(), t.karar), (None, 0, Some("ret")));
        assert_eq!(tensip_coz("Dosya incelendi. Gereği düşünüldü.").karar, None);
    }

    /// Kayda yazılıp geri okunan içerik aynı kalır; kalem kararı kalem türüne göre özetlenir.
    #[test]
    fn json_ve_kalem_karari() {
        let t = tensip_coz(&format!(
            "Dosya ve 01/06/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin KABULÜNE, \
             2-ÖRNEK A.Ş. ' de Çalışan Kamu durumuna göre maaşının 1/4 üne, tazminatlarının tamamına,(Adres:X) haciz konulması talebinin REDDİNE BORÇLU İŞTEN AYRILMIŞTIR, \
             3-20XY456 plakalı araca HACİZ konulması talebinin REDDİNE ARAÇ DEVREDİLMİŞTİR{SON}"
        ));
        assert_eq!(TensipIcerigi::jsondan(&t.json()), t);
        assert_eq!(t.kalem_karari("arac"), Some(("kismen", "ARAÇ DEVREDİLMİŞTİR".to_string())));
        assert_eq!(t.kalem_karari("maas"), Some(("ret", "BORÇLU İŞTEN AYRILMIŞTIR".to_string())));
        assert_eq!(t.kalem_karari("banka"), None);
        assert!(t.kararlar[1].kalem.kamu_mu());
        let talep = talep_coz(&format!("1-ÖRNEK BANKASI ANONİM ŞİRKETİ,DENEME BANKASI A.Ş. nın {HESAPLAR} hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesini, 2-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 5/6 numaralı parsele, haciz konulmasını talep ederim."));
        assert_eq!(TalepIcerigi::jsondan(&talep.json()), talep);
        assert_eq!(talep.kalemler[0].konular(), vec!["ÖRNEK BANKASI ANONİM ŞİRKETİ", "DENEME BANKASI A.Ş."]);
        assert_eq!(talep.kalemler[1].konular(), vec!["DENİZLİ / PAMUKKALE / ÖRNEK / 5/6"]);
        let y = HacizYazisi { muhataplar: vec!["X BANKASI".into()], haciz_gunu: NaiveDate::from_ymd_opt(2026, 11, 10) };
        assert_eq!(HacizYazisi::jsondan(&y.json()), y);
        // Bozuk / eksik kayıt: boş içerik, çökme yok.
        assert_eq!(TensipIcerigi::jsondan(&json!({"kararlar": [{"karar": "uydurma"}]})), TensipIcerigi::default());
        assert_eq!(kalem_sabiti("uydurma"), "diger");
    }

    /// PDF metni kaba çıkar: sözcükler bitişik ya da satırlara bölünmüş gelebilir. Okuyucu ikisine de dayanmalı.
    #[test]
    fn mahrumiyet_ve_tapu() {
        let ekleme = "ÖRNEK 1. İcra Dairesi\nDosya No\nBorçlu Adı Soyadı\n:\n:\n2025/123 İcra\nÖRNEK KİŞİ\nPlaka(lar)\nŞerh Türü\n:\n:\nAlacak Tutarı\n:\n34ABC123\nHaciz\n1.000,00 TL\n\
                      UYAP - TNB entegrasyonu kapsamında aşağıda belirtilen plaka(lar) üzerine yukarıda numarası yazılı dosya\nüzerinden mahrumiyet eklenmiştir.\nTarih\n: 06/01/2026 10:15";
        let m = mahrumiyet_coz(ekleme);
        assert_eq!((m.islem, m.plakalar.clone(), m.zaman.map(|z| z.to_string())), ("ekleme", vec!["34ABC123".to_string()], Some("2026-01-06 10:15:00".to_string())));
        assert_eq!(Mahrumiyet::jsondan(&m.json()), m);
        // Bitişik metin (PDF operandları ardışık) ve iki plaka; kaldırma.
        let m = mahrumiyet_coz("Dosya No:2025/123Plaka(lar):34 ABC 123, 20XY4567Tarih:17/09/2026 14:02UYAP - TNB entegrasyonu kapsamında aşağıda belirtilen plaka(lar) üzerine konulan mahrumiyet kaldırılmıştır.");
        assert_eq!((m.islem, m.plakalar), ("kaldirma", vec!["34ABC123".to_string(), "20XY4567".to_string()]));
        // Tarih ve dosya numarası plaka sanılmaz; metin tanınmazsa "belirsiz".
        let m = mahrumiyet_coz("Dosya No: 2025/9009 İcra Tarih: 06/01/2026 10:15");
        assert_eq!((m.islem, m.plakalar.len()), ("belirsiz", 0));

        let t = tapu_cevabi_coz("T.C.\nÖRNEK VALİLİĞİ\nTapu ve Kadastro Bölge Müdürlüğü\nÖRNEK Tapu Müdürlüğü\n28/10/2026\nYevmiye No: 12345\nKonu: İcrai Haciz Tesisi\n\
                                 İlgi sayılı yazınıza istinaden aşağıdaki tabloda belirtilen taşınmazlara İcrai Haciz Tesisi işlemi yukarıdaki tarih ve\nyevmiye numarası ile yapılmıştır.");
        assert_eq!((t.yapildi, t.yevmiye.as_str(), t.gun), (Some(true), "12345", NaiveDate::from_ymd_opt(2026, 10, 28)));
        assert!(t.tasinmazlar.is_empty(), "tablo yoksa taşınmaz da yok");
        assert_eq!(TapuCevabi::jsondan(&t.json()), t);
        // Taşınmaz tablosu (gerçek belgedeki satır düzeni; adlar uydurma): ada'sız ve adalı satır, satır başında sıra
        // numarası, "Parsel" sözcüğü alt satırda. Anahtarlar talepteki ve şerh yazısındaki anahtarlarla aynıdır.
        let tablo = "İlgi sayılı yazınıza istinaden aşağıdaki tabloda belirtilen taşınmazlara İcrai Haciz Tesisi işlemi yukarıdaki tarih ve\nyevmiye numarası ile yapılmıştır.\n\
                     Sistem Tapu Bölümü Tanım Taşınmazlar Ve Hisseler\n1\nDENİZLİ/PAMUKKALE YENİ KÖY Köyü 3716\nParsel - (TCN:11111111110) (SN:123456789) Hisse Bilgisi :\nTam Mülkiyet\n\
                     2\nDENİZLİ/PAMUKKALE ÖRNEK Mahallesi 105 Ada 7 Parsel\n- (TCN:11111111110) (SN:123456780) Hisse Bilgisi : Tam";
        let t = tapu_cevabi_coz(tablo);
        let talep1 = kalem_cumlesi("DENİZLİ ilindeki, PAMUKKALE ilçesindeki, YENİKÖY mahalle/köyündeki, 3716 numaralı parsele, haciz");
        let serh2 = Parsel { il: "DENİZLİ".into(), ilce: "PAMUKKALE".into(), mahalle: "ÖRNEK".into(), ada: "0105".into(), parsel: "7".into(), bagimsiz: String::new() };
        assert_eq!(t.tasinmazlar, vec![talep1.tasinmaz_anahtari().unwrap(), serh2.anahtar()]);
        assert_eq!(TapuCevabi::jsondan(&t.json()), t);
        assert_eq!(tapu_cevabi_coz("Talep edilen işlem yapılamamıştır. Yevmiye No : 7").yapildi, Some(false));
        assert_eq!(tapu_cevabi_coz("Bilgi edinilmiştir.").yapildi, None);
    }

    #[test]
    fn haciz_yazisi() {
        let u = crate::udf_oku::Udf {
            metin: String::new(),
            alanlar: vec![
                ("ucuncuSahisAdiSoyadi".into(), "ÖRNEK BANKASI  ANONİM ŞİRKETİ".into()),
                ("borcluAdiSoyadi".into(), "ÖRNEK KİŞİ".into()),
                ("ucuncuSahisAdiSoyadi".into(), "DENEME BANKASI A.Ş.".into()),
                ("ucuncuSahisAdiSoyadi".into(), "ÖRNEK BANKASI ANONİM ŞİRKETİ".into()),
                ("hacizTarihi".into(), "10/11/2026".into()),
            ],
        };
        let y = haciz_yazisi_coz(&u);
        assert_eq!(y.muhataplar, vec!["ÖRNEK BANKASI ANONİM ŞİRKETİ", "DENEME BANKASI A.Ş."]);
        assert_eq!(y.haciz_gunu, NaiveDate::from_ymd_opt(2026, 11, 10));
        assert_eq!(haciz_yazisi_coz(&crate::udf_oku::Udf::default()), HacizYazisi::default());
    }

    /// Şerh yazısı: parsel tablosu veri alanlarından; talepteki taşınmaz kalemiyle anahtar üzerinden eşleşir (talepte
    /// mahalle bitişik ve eksiz, tapuda "… K" / "… M" ekli; ada boş olabilir).
    #[test]
    fn serh_yazisi_ve_anahtar() {
        let alan = |a: &str, v: &str| (a.to_string(), v.to_string());
        let u = crate::udf_oku::Udf {
            metin: String::new(),
            alanlar: vec![
                alan("il_Ilce", "DENİZLİ"), alan("tarih", "27/10/2026"), alan("serh", "İcrai  Haciz"), alan("rowXb", ""),
                alan("siraNo", "1"), alan("ili_ilcesi", "DENİZLİ / PAMUKKALE"), alan("mah_Koy", "YENİ KÖY K"), alan("adaNo", ""), alan("parsel", "1234"), alan("bagimsizBolum", ""),
                alan("siraNo", "2"), alan("ili_ilcesi", "DENİZLİ / PAMUKKALE"), alan("mah_Koy", "ÖRNEK M"), alan("adaNo", "0105"), alan("parsel", "7"), alan("bagimsizBolum", "3"),
            ],
        };
        let s = serh_yazisi_coz(&u);
        assert_eq!((s.serh.as_str(), s.gun, s.parseller.len()), ("İcrai Haciz", NaiveDate::from_ymd_opt(2026, 10, 27), 2));
        assert_eq!(s.parseller[0], Parsel { il: "DENİZLİ".into(), ilce: "PAMUKKALE".into(), mahalle: "YENİ KÖY".into(), ada: String::new(), parsel: "1234".into(), bagimsiz: String::new() });
        assert_eq!(s.parseller[0].konu(), "DENİZLİ / PAMUKKALE / YENİ KÖY / 1234");
        assert_eq!(s.parseller[1].konu(), "DENİZLİ / PAMUKKALE / ÖRNEK / 0105/7 (bağımsız bölüm 3)");
        let c = kalem_cumlesi("DENİZLİ ilindeki, PAMUKKALE ilçesindeki, YENİKÖY mahalle/köyündeki, 1234 numaralı parsele, haciz");
        assert_eq!(c.tasinmaz_anahtari(), Some(s.parseller[0].anahtar()));
        // "ada/parsel" yazımı, baştaki sıfırlar ve "MAH." eki.
        let c2 = kalem_cumlesi("DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK MAH. mahalle/köyündeki, 105/7 numaralı parsele, haciz");
        assert_eq!(c2.tasinmaz_anahtari(), Some(s.parseller[1].anahtar()));
        assert_ne!(s.parseller[0].anahtar(), s.parseller[1].anahtar());
        // Adın parçası olan "KÖY" atılmaz; "0" ada yok sayılır.
        assert_eq!(mahalle_adi("ÖRNEK KÖY"), "ÖRNEK KÖY");
        assert_eq!(tasinmaz_anahtari("A", "B", "C K", "0", "012"), tasinmaz_anahtari("a", "b", "c", "", "12"));
        assert_eq!(SerhYazisi::jsondan(&s.json()), s);
        assert_eq!(serh_yazisi_coz(&crate::udf_oku::Udf::default()), SerhYazisi::default());
        assert_eq!(kalem_cumlesi("34ABC123 plakalı araca HACİZ").tasinmaz_anahtari(), None);
    }

    /// Müzekkere: konu sabit cümleden, muhatap başlıktan ya da veri alanından. Kalıplar gerçek yazılardan (iki maaş
    /// karar yazısı, serbest metinli ve şablonlu posta çeki yazısı); adlar uydurma.
    #[test]
    fn muzekkere() {
        let udf = |metin: &str, alanlar: &[(&str, &str)]| crate::udf_oku::Udf { metin: metin.to_string(), alanlar: alanlar.iter().map(|(a, v)| (a.to_string(), v.to_string())).collect() };
        // Maaş, serbest metin: muhatap "… ESAS" satırı ile "ALACAKLI" arasında; tarih başlıkta.
        let m = muzekkere_coz(&udf(
            "\tT.C.\n\tDENİZLİ\t03/11/2026\n\t1. İCRA DAİRESİ\n\t2026/123 ESAS\n\nÖRNEK İNŞAAT\nLİMİTED ŞİRKETİ\n\n\t\n\nALACAKLI\t: ÖRNEK BANKASI\nVEKİLİ\t: Av. ÖRNEK KİŞİ\nBORÇLU\t: DENEME KİŞİ, 11111111110  TC Nolu, \nBORÇ MİKTARI\t: 10.000,00 TL.\n\n\
             Yukarıda yazılı dosyamıza kayıt edilen alacağın tahsili için borçlunun almakta olduğu maaş veya ücretinin borç bitinceye kadar 1/4 üne, haczine karar verilmiştir.",
            &[],
        ));
        assert_eq!((m.konu, m.muhatap.as_str(), m.gun), ("maas", "ÖRNEK İNŞAAT LİMİTED ŞİRKETİ", NaiveDate::from_ymd_opt(2026, 11, 3)));
        // Posta çeki, serbest metin: "maaş hesabı hariç" geçse de konu posta çekidir; tarih ESAS satırındadır.
        let m = muzekkere_coz(&udf(
            "Not: Bu Belge 5070 Sayılı Kanun Hükümlerine Göre Elektronik Olarak İmzalanmıştır.\n\tT.C.\n\tDENİZLİ\n\t1. İCRA DAİRESİ\n\t2026/123 ESAS\t\t\t24/11/2026\n\nDENİZLİ PTT MÜDÜRLÜĞÜ\n\t\nALACAKLI\t: ÖRNEK A.Ş.\nBORÇLU\t: DENEME KİŞİ\nBORÇ MİKTARI: 5.000,00 TL.\n\n\
             Borçlu adına yapılan sorgulama sonucu posta çeki hesabı olduğu UYAP sistemi tarafından tespit edilmiştir.\nMaaş hesabı hariç olmak üzere dosya borcunu karşılayacak miktarın haczi ile bloke altına alınmasına karar verilmiştir. 25/11/2026",
            &[],
        ));
        assert_eq!((m.konu, m.muhatap.as_str(), m.gun), ("posta_ceki", "DENİZLİ PTT MÜDÜRLÜĞÜ", NaiveDate::from_ymd_opt(2026, 11, 24)));
        // Şablonlu: muhatap ve tarih veri alanlarından.
        let m = muzekkere_coz(&udf(
            "\tT.C.\n\tDENİZLİ\t25/11/2026\n\t1. İCRA DAİRESİ\n\t2026/123 ESAS\n\n PTT 1. BÖLGE  MÜDÜRLÜĞÜ\n\nALACAKLI\t: X\n\nborçlusunun UYAP üzerinden yapılan sorgulamada posta çeki hesabı olduğu saptandığından MAAŞ HESABI HARİÇ OLMAK ÜZERE bu hesabın haczine karar verilmiştir.",
            &[("tarih", "25/11/2026"), ("gidecegiBirimAdiUstBaslik", "PTT 1. BÖLGE  MÜDÜRLÜĞÜ"), ("gidecegiBirimAdi", "PTT 1. BÖLGE  MÜDÜRLÜĞÜ")],
        ));
        assert_eq!((m.konu, m.muhatap.as_str(), m.gun), ("posta_ceki", "PTT 1. BÖLGE MÜDÜRLÜĞÜ", NaiveDate::from_ymd_opt(2026, 11, 25)));
        assert_eq!(Muzekkere::jsondan(&m.json()), m);
        // Haciz müzekkeresi olmayan genel yazı: konu "diger" (zincire aday olarak bağlanmışsa çıkarılır).
        let m = muzekkere_coz(&udf("\tT.C.\n\t1. İCRA DAİRESİ\n\t2026/123 ESAS\n\nÖRNEK VERGİ DAİRESİ\n\nALACAKLI : X\n\nDosyamız borçlusunun adres bilgilerinin bildirilmesi rica olunur.", &[]));
        assert_eq!((m.konu, m.muhatap.as_str(), m.gun), ("diger", "ÖRNEK VERGİ DAİRESİ", None));
        assert_eq!(muzekkere_coz(&crate::udf_oku::Udf::default()).konu, "diger");
        // Kesintinin dairenin posta çeki hesabına yatırılmasını isteyen MAAŞ yazısı posta çeki haczi değildir.
        let m = muzekkere_coz(&udf("\t2026/123 ESAS\n\nÖRNEK A.Ş.\n\nALACAKLI : X\n\nBorçlunun almakta olduğu maaş veya ücretinin 1/4 ünün haczine karar verilmiştir. Kesintilerin dairemizin posta çeki hesabına yatırılması rica olunur.", &[]));
        assert_eq!(m.konu, "maas");
        assert_eq!(Muzekkere::jsondan(&json!({"konu": "uydurma"})).konu, "diger");
    }

    /// Alacak haczi evrakı ve SGK haciz raporu (UYAP'ın PDF'leri): satırlı metin (`pdf_metin`) ve bitişik / Türkçe
    /// harfleri düşmüş metin (kaba okuyucu) aynı sonucu verir. Talepteki kalem cümlesi aynı hedefi yazar.
    #[test]
    fn alacak_ve_sgk_haczi() {
        let satirli = "T.C.\nDosya No\nTarafın Adı Soyadı\n: :\nTarih\n:09/01/2026 09:12\nÖRNEK 1. İcra Dairesi\n2025/123 İcra\nÖRNEK KİŞİ\nHaciz Tipi\nHaciz Tutarı\nHaciz Nedeni\n: : :\n\
                       Birim Adı - Dosya No\n:DENEME 2. İcra Dairesi - 2024/4567\nHaciz\n12.345,67 TL\nTarafların Talebi\n\
                       UYAP ortamında ÖRNEK KİŞİ aşağıda belirtilen dosyalardaki alacakları üzerine yukarıda numarası yazılı\ndosyadan haciz konulmuştur.";
        let a = alacak_haczi_coz(satirli);
        assert_eq!((a.islem, a.hedefler.clone(), a.tutar, a.zaman.map(|z| z.to_string())),
                   ("ekleme", vec!["DENEME 2. İcra Dairesi - 2024/4567".to_string()], Some(1_234_567), Some("2026-01-09 09:12:00".to_string())));
        assert_eq!(AlacakHaczi::jsondan(&a.json()), a);
        let b = alacak_haczi_coz("Tarih:09/01/2026 09:12ÖRNEK 1. İcra Dairesi2025/123 İcraBirim Adı - Dosya No:DENEME 2. İcra Dairesi - 2024/4567Haciz12.345,67 TLaşağıda belirtilen dosyalardaki alacakları üzerine yukarıda numarası yazılıdosyadan haciz konulmuştur.");
        assert_eq!((b.islem, b.hedefler, b.tutar), ("ekleme", a.hedefler.clone(), Some(1_234_567)));
        assert_eq!((alacak_haczi_coz("Dosya No: 2025/123").islem, alacak_haczi_coz("dosyadan konulan haciz kaldırılmıştır.").islem), ("belirsiz", "kaldirma"));
        let c = kalem_cumlesi("Alacaklı olduğu dosyalar sorgusu sonucu gelen DENEME 2. İcra Dairesi 2024/4567 İcra Dosyası haciz");
        assert_eq!((c.kalem, c.konular()), ("alacak", a.hedefler.clone()));
        let c = kalem_cumlesi("UYAP – SGK Haciz entegrasyonu sorgu sonucu gelen SGK İşyeri (Tescil) hak ve alacaklarına haciz");
        assert_eq!((c.kalem, c.konular()), ("sgk", vec!["SGK İşyeri (Tescil)".to_string()]));
        assert_eq!(KalemCumlesi::jsondan(&c.json()), c);

        let rapor = "Birim Adı : ÖRNEK İcra Dairesi 12/11/2026 10:30\nDosya No : 2026/12345\nTC/Vergi No : 1111111110\nKişi/Kurum Adı : ÖRNEK SANAYİ VE TİCARET LİMİTED ŞİRKETİ\n\
                     SGK İşyeri (Tescil) SGK Kayıt Türü :\nİcra Türü : İcra\nHaciz Tarihi : 12/11/2026\nBorç Tutarı : 123.456,78 TL\nKesinti Tipi : Toplam Tutar Kesinti\n\
                     UYAP-SGK Haciz Entegrasyonu Kapsamında İlgili Kişi/Kurumun SGK Kayıtlarına Yukarıdaki\nBilgiler Doğrultusunca Haciz Eklenmiştir.";
        let s = sgk_haczi_coz(rapor);
        assert_eq!((s.islem, s.kisi.as_str(), s.haciz_gunu, s.kesinti.as_str(), s.tutar),
                   ("ekleme", "ÖRNEK SANAYİ VE TİCARET LİMİTED ŞİRKETİ", NaiveDate::from_ymd_opt(2026, 11, 12), "Toplam Tutar Kesinti", Some(12_345_678)));
        assert_eq!(SgkHaczi::jsondan(&s.json()), s);
        // Kaba okuyucunun metni: Türkçe harfler düşmüş, satır yok. Karar ve gün yine okunur.
        let kaba = sgk_haczi_coz("craDairesiBirim Ad :Dosya No :2026/12345HacizTarihi:12/11/2026Yukardaki Bilgiler Dorultusunca Haciz Eklenmitir.");
        assert_eq!((kaba.islem, kaba.haciz_gunu), ("ekleme", NaiveDate::from_ymd_opt(2026, 11, 12)));
        assert_eq!((sgk_haczi_coz("SGK kayıtlarındaki haciz kaldırılmıştır.").islem, sgk_haczi_coz("Sorgu sonucu").islem), ("kaldirma", "belirsiz"));
    }

    /// Gerçek belgelerle elle sınama (belgeler depoya girmez): klasördeki her dosya UYAP'tan indirilmiş bir belgedir.
    /// Yalnız kalem kodları, kararlar ve sayılar yazdırılır (ad, plaka, parsel, banka adı yazdırılmaz).
    /// `CU_ORNEK_BELGE=<klasör> cargo test --lib icra_haciz_belge::tests::gercek_belgeler -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_belgeler() {
        let klasor = std::env::var("CU_ORNEK_BELGE").expect("CU_ORNEK_BELGE verilmeli");
        let mut yollar: Vec<_> = std::fs::read_dir(&klasor).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
        yollar.sort();
        let ozet = |k: &KalemCumlesi| {
            let ayrinti = match k.kalem {
                "arac" => format!("plaka {} harf", k.plaka.chars().count()),
                "tasinmaz" => format!("il {} ilçe {} mahalle {} parsel {}", !k.il.is_empty(), !k.ilce.is_empty(), !k.mahalle.is_empty(), !k.parsel.is_empty()),
                "banka" => format!("{} banka", k.bankalar.len()),
                "maas" => format!("işveren {} adres {} durum '{}' kamu {}", !k.isveren.is_empty(), !k.adres.is_empty(), k.calisma_durumu, k.kamu_mu()),
                _ => format!("{} harf", k.metin.chars().count()),
            };
            format!("{}({ayrinti})", k.kalem)
        };
        let (mut talep_n, mut tensip_n, mut yazi_n, mut diger_kalem) = (0, 0, 0, 0);
        for p in yollar {
            let Ok(bayt) = std::fs::read(&p) else { continue };
            if bayt.starts_with(b"%PDF") {
                // UYAP'ın kendi PDF'leri: programın metin çıkarıcısıyla (banka PDF'lerini okuyamaz; onlarda metin boş çıkar).
                let metin = crate::icra_tebligat::pdf_govde_metni(&bayt);
                if let Ok(k) = std::env::var("CU_METIN_KLASOR") {
                    // Kalıp incelemesi için ham metin (kişisel veri içerir: klasör depo DIŞINDA olmalı).
                    let ad = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let _ = std::fs::write(std::path::Path::new(&k).join(format!("{ad}.txt")), &metin);
                }
                let (m, t) = (mahrumiyet_coz(&metin), tapu_cevabi_coz(&metin));
                println!("PDF    | metin {} harf | mahrumiyet: {} ({} plaka, zaman {}) | tapu: yapıldı {:?}, yevmiye {}, gün {}",
                         metin.chars().count(), m.islem, m.plakalar.len(), m.zaman.is_some(), t.yapildi, !t.yevmiye.is_empty(), t.gun.is_some());
                // Yeni okuyucular: yazı tipini çözen metin çıkarıcıyla (okunamazsa kaba metinle).
                let yeni = crate::pdf_metin::metin_ya_da_kaba(&bayt);
                let (a, s) = (alacak_haczi_coz(&yeni), sgk_haczi_coz(&yeni));
                let (m2, t2) = (mahrumiyet_coz(&yeni), tapu_cevabi_coz(&yeni));
                println!("       | yeni metin {} harf | alacak: {} ({} hedef, tutar {}, zaman {}) | sgk: {} (kişi {}, gün {}, kesinti {}, tutar {}) | mahrumiyet aynı: {} | tapu aynı: {}",
                         yeni.chars().count(), a.islem, a.hedefler.len(), a.tutar.is_some(), a.zaman.is_some(),
                         s.islem, !s.kisi.is_empty(), s.haciz_gunu.is_some(), !s.kesinti.is_empty(), s.tutar.is_some(), m2 == m,
                         (t2.yapildi, &t2.yevmiye, t2.gun) == (t.yapildi, &t.yevmiye, t.gun));
                if !t2.tasinmazlar.is_empty() {
                    // Anahtarların yalnız biçimi: il / ilçe+mahalle harf sayısı, ada var mı, parsel hane sayısı.
                    let bicim = |a: &String| { let p: Vec<&str> = a.split('|').collect(); format!("{}|{}|{}|{}", p[0].chars().count(), p[1].chars().count(), !p[2].is_empty(), p[3].len()) };
                    println!("       | tapu cevabı tablosu: {} taşınmaz ({})", t2.tasinmazlar.len(), t2.tasinmazlar.iter().map(bicim).collect::<Vec<_>>().join(", "));
                }
                continue;
            }
            let Some(u) = crate::udf_oku::oku(&bayt) else { continue };
            if let Some(t) = u.alan("talepAciklama") {
                let c = talep_coz(t);
                talep_n += 1;
                diger_kalem += c.kalemler.iter().filter(|k| k.kalem == "diger").count();
                println!("TALEP  | {} kalem: {}", c.kalemler.len(), c.kalemler.iter().map(ozet).collect::<Vec<_>>().join(", "));
            } else if u.alan("kararAciklama").is_some() || tr_kucuk(&u.metin).contains("karar") && u.alanlar.is_empty() && tr_kucuk(&u.metin).contains("incelendi") {
                let c = tensip_coz(u.alan("kararAciklama").unwrap_or(&u.metin));
                tensip_n += 1;
                diger_kalem += c.kararlar.iter().filter(|k| k.kalem.kalem == "diger").count();
                println!(
                    "TENSİP | talep günü {} | karar {:?} | {}",
                    c.talep_gunu.is_some(),
                    c.karar,
                    c.kararlar.iter().map(|k| format!("{}→{}{}", ozet(&k.kalem), k.karar, if k.gerekce.is_empty() { String::new() } else { format!(" (gerekçe {} harf)", k.gerekce.chars().count()) })).collect::<Vec<_>>().join(", ")
                );
            } else if !u.alan_hepsi("ucuncuSahisAdiSoyadi").is_empty() {
                let y = haciz_yazisi_coz(&u);
                yazi_n += 1;
                println!("YAZI   | {} muhatap | haciz günü {}", y.muhataplar.len(), y.haciz_gunu.is_some());
            } else if !u.alan_hepsi("ili_ilcesi").is_empty() {
                let s = serh_yazisi_coz(&u);
                let bicim = |a: String| { let p: Vec<&str> = a.split('|').collect(); format!("{}|{}|{}|{}", p[0].chars().count(), p[1].chars().count(), !p[2].is_empty(), p[3].len()) };
                println!("       | şerh yazısı anahtarları: {}", s.parseller.iter().map(|p| bicim(p.anahtar())).collect::<Vec<_>>().join(", "));
                println!("ŞERH   | şerh {} harf | gün {} | {} parsel: {}", s.serh.chars().count(), s.gun.is_some(), s.parseller.len(),
                         s.parseller.iter().map(|p| format!("il {} ilçe {} mahalle {} ada {} parsel {} bb {}", !p.il.is_empty(), !p.ilce.is_empty(), p.mahalle.split_whitespace().count(), !p.ada.is_empty(), !p.parsel.is_empty(), !p.bagimsiz.is_empty())).collect::<Vec<_>>().join(" ; "));
            } else {
                let m = muzekkere_coz(&u);
                println!("ÖTEKİ  | {} alan | metin {} harf | müzekkere: konu {} | muhatap {} sözcük | gün {}", u.alanlar.len(), u.metin.chars().count(), m.konu, m.muhatap.split_whitespace().count(), m.gun.is_some());
            }
        }
        println!("TOPLAM talep {talep_n} | tensip {tensip_n} | haciz yazısı {yazi_n} | tanınmayan kalem {diger_kalem}");
    }
}
