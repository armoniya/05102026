//! Taleplerim (05.12.2026, kullanıcı isteği): gönderilmiş talepler ve sonuçları. İcra Takip Süreçleri'nde ayrı sekme;
//! Haciz sekmesinin liste altyapısıyla (süzgeç, sıralama, seçim) gösterilir ([`crate::icra_haciz_liste::Gorunum::Talep`]).
//! Yalnız büro veritabanı; UYAP'a istek atmaz.
//!
//! Üç kaynak:
//!   1. Portal haciz talebi zinciri (`haciz_zincir`, kaynak `portal`): kararı yoksa bekler, karar (kabul / ret …)
//!      okunduysa sonuçlanmıştır; tensibi okunamadıysa (`belirsiz`) "Tensip okunamadı".
//!   2. Avukat portal genel / tebligat talepleri (evrak listesinde "Avukat Portal … Talebi", haciz dışı): kendisinden
//!      sonra (aynı gün dahil) haciz zincirine bağlanmamış bir tensip zaptı varsa sonuçlanmıştır. Tensip, sırayla en
//!      eski talebe bağlanır.
//!   3. Programdan gönderilen talepler (`haciz_talebi_gonderim`; gönderildi ya da ulaştığı belirsiz) ki gönderim
//!      gününden sonra dosyanın evrak listesinde hiç portal talebi görülmedi: evrak listesi alınmamış olabilir.
//!      Kullanıcının UYAP portalında (programın vekil sunucusu üzerinden) gönderdiği talepler de buraya yazılır
//!      (kalem `portal`, 07.12.2026; bkz. [`crate::portal_talep`]).
//!
//! Karar süresi 3 iş günü (haciz zinciriyle aynı eşik; zincir satırında zincirin kendi son günü kullanılır, ötekilerde
//! hafta sonu atlanarak sayılır). Talebi [`ESKI_BEKLEYIS_GUN`] günden eski bekleyen satırlar "Eski kayıt" grubundadır
//! (açılışta gizli).
//!
//! Hesaba aktarma talebi (07.12.2026, kullanıcı: "reddiyat banka ödeme dekontu ile ödeme yapılıyor … talebimizin
//! sonucuna ulaştığımız anlamına geliyor"; 08.12.2026: "sadece borçlu tarafından yapılan ödemelerin hesaba
//! aktarılması talebinde dekont gelince tamamlandı olarak kabul edilmeli"): yalnız "Borçlu Tarafından Yapılan
//! Ödemelerin Hesaba Aktarılması" talebi, kendisinden sonra (aynı gün dahil) gelen bir "Reddiyat Banka Ödeme Dekontu"
//! ile de sonuçlanmış sayılır. Dekont, sırayla en eski hesaba aktarma talebine bağlanır. Öteki talepler (avans iadesi
//! dahil) yalnız tensiple sonuçlanır.
//!
//! Elle "Tamamlandı" (07.12.2026, kullanıcı isteği): kabule ilişkin tensip bulunmayan ama işi yapılmış talep işaretlenir
//! (`talep_tamam`, şema 0045; işaretleyen şema 0047); satır "Elle tamamlandı" grubuna geçer (açılışta gizli), oradan
//! geri alınabilir.
//!
//! Sonuçlananlar ve personel raporu (08.12.2026, kullanıcı: "bir personelin bugün yaptığı işi raporlayabilmesi için
//! taleplerim kısmında tamamlanan talepleri de görebilmesini istiyorum"): sonuçlanan talep listeden düşmez, "Sonuçlandı"
//! grubuna geçer (açılışta gizli). Sonuçlanan ve elle tamamlanan satırlar sonuç gününden sonra büro ayarındaki gün
//! sayısı kadar görünür ([`sonuc_gunu_oku`]); rapor bu süreden eskiye uzanırsa raporun ilk gününe kadar. Satırda
//! gönderen (programdan / vekil sunucudan gönderende kayıtlı hesap; evrak listesindeki talebe gönderim kaydı
//! [`ESLESME_GUN`] gün içinde eşlenir) ve elle tamamlayan personel görünür. Rapor ([`Rapor`]): tarih aralığında
//! personelin gönderdiği ve tamamladığı talepler. Veritabanına yeni kayıt eklenmez: sonuç evrak listesinden hesaplanır.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_haciz_liste::{genis, kod, sayi, tarih, tur_adi, tur_grubu, DosyaBilgi, Ham, Hucre, Satir, Sutun, TalepBag, ESKI_BEKLEYIS_GUN};
use crate::icra_sorgu_liste::kume_bul;

fn hata(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Karar (tensip) için beklenen süre: iş günü.
pub const KARAR_IS_GUNU: i64 = 3;

/// Sonuçlanan talebin listede kaldığı gün (büro ayarı yoksa).
pub const SONUC_GUN_VARSAYILAN: i64 = 30;
pub const SONUC_GUN_EN_COK: i64 = 3650;
const AYAR: &str = "taleplerim";

/// Programdan gönderim kaydı ile evrak listesindeki portal talebi arasında en çok geçebilecek gün (eşleme için).
pub const ESLESME_GUN: i64 = 7;

pub const GRUPLAR: [(&str, &str, &str); 7] = [
    ("gecikti", "Karar gecikti", "kritik"),
    ("bekliyor", "Karar bekleniyor", "bilgi"),
    ("gorulmedi", "UYAP'ta görülmedi", "uyari"),
    ("belirsiz", "Tensip okunamadı", "notr"),
    ("eski", "Eski kayıt", "notr"),
    ("sonuc", "Sonuçlandı", "iyi"),
    ("tamam", "Elle tamamlandı", "iyi"),
];

/// Anahtar biçimi geçerli mi (`z:` / `e:` / `g:`; bkz. şema 0045).
fn anahtar_gecerli(a: &str) -> bool {
    a.len() <= 120 && matches!(a.split(':').next(), Some("z" | "e" | "g")) && a.chars().all(|c| c.is_alphanumeric() || matches!(c, ':' | '_' | '-'))
}

/// Elle "Tamamlandı" işaretini yazar ya da (`geri`) kaldırır. `yazan`: işaretleyen hesap. Yalnız büro veritabanı.
pub fn tamam_yaz<C: GenericClient>(c: &mut C, anahtar: &str, dosya: i64, geri: bool, yazan: &str) -> Result<Value, String> {
    let anahtar = anahtar.trim();
    if !anahtar_gecerli(anahtar) {
        return Err("Talep kimliği geçersiz.".into());
    }
    let yazan: String = yazan.trim().chars().take(200).collect();
    let n = if geri {
        c.execute("DELETE FROM talep_tamam WHERE anahtar = $1", &[&anahtar]).map_err(hata)?
    } else {
        c.execute("INSERT INTO talep_tamam (anahtar, dosya_id, yazan) VALUES ($1, $2, $3) ON CONFLICT (anahtar) DO NOTHING", &[&anahtar, &dosya, &yazan]).map_err(hata)?
    };
    Ok(json!({"degisen": n}))
}

/// Büro ayarı: sonuçlanan talebin listede kaldığı gün.
pub fn sonuc_gunu_oku<C: GenericClient>(c: &mut C) -> Result<i64, String> {
    let d: Option<Value> = c.query_opt("SELECT deger FROM buro_ayar WHERE anahtar = $1", &[&AYAR]).map_err(hata)?.map(|r| r.get(0));
    Ok(d.and_then(|d| d["sonuc_gun"].as_i64()).filter(|n| (1..=SONUC_GUN_EN_COK).contains(n)).unwrap_or(SONUC_GUN_VARSAYILAN))
}

pub fn ayar<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    Ok(json!({"sonuc_gun": sonuc_gunu_oku(c)?, "varsayilan": SONUC_GUN_VARSAYILAN, "en_cok": SONUC_GUN_EN_COK}))
}

pub fn ayar_yaz<C: GenericClient>(c: &mut C, g: &Value) -> Result<Value, String> {
    let n = g["sonuc_gun"].as_i64().ok_or("Gün sayısı girilmedi.")?;
    if !(1..=SONUC_GUN_EN_COK).contains(&n) {
        return Err(format!("Gün sayısı 1 ile {SONUC_GUN_EN_COK} arasında olmalı."));
    }
    c.execute(
        "INSERT INTO buro_ayar (anahtar, deger) VALUES ($1, $2) ON CONFLICT (anahtar) DO UPDATE SET deger = EXCLUDED.deger, guncellendi = now()",
        &[&AYAR, &json!({"sonuc_gun": n})],
    )
    .map_err(hata)?;
    ayar(c)
}

/// Kodsuz, kısa metin sütunu (süzgeçte değerler listelenir).
const fn yazi(k: &'static str, ad: &'static str) -> Sutun {
    Sutun { k, ad, kodlu: false, sayi: false, tarih: false, genis: false }
}

pub static SUTUNLAR: [Sutun; 11] = [
    kod("tur", "Talep"),
    genis("konu", "Konu"),
    tarih("talep_gunu", "Talep günü"),
    sayi("gecen", "Geçen gün"),
    tarih("son", "Karar son günü"),
    kod("sonuc", "Sonuç"),
    tarih("sonuc_gunu", "Sonuç günü"),
    yazi("gonderen", "Gönderen"),
    yazi("tamamlayan", "Tamamlayan"),
    kod("kaynak", "Kaynak"),
    tarih("kontrol", "Evrak listesi"),
];

pub const DUZEN: [&str; 16] =
    ["birim", "dosya_no", "borclu", "grup", "tur", "talep_gunu", "gecen", "son", "sonuc", "sonuc_gunu", "gonderen", "tamamlayan", "konu", "kaynak", "kontrol", "alacakli"];

fn sutun_sirasi(k: &str) -> usize {
    SUTUNLAR.iter().position(|s| s.k == k).expect("Taleplerim sütunu")
}

/// Taleplerim satırının bir sütunu (günlük iş raporu için).
pub(crate) fn hucre<'a>(s: &'a Satir, k: &str) -> &'a Hucre {
    &s.alan[sutun_sirasi(k)]
}

/// Kaynak sütununun etiketi.
pub fn kaynak_etiketi(kod: &str) -> &'static str {
    match kod {
        "uyap" => "UYAP evrak listesi",
        "program" => "Programdan (UYAP'ta görülmedi)",
        "portal" => "Portaldan gönderildi (evrak listesi alınmadı)",
        "tensip" => "Tensibin ekinde (talep listede ayrı görünmüyor)",
        _ => "(boş)",
    }
}

/// Sonuç sütununun etiketi.
pub fn sonuc_etiketi(kod: &str) -> &'static str {
    match kod {
        "tensip" => "Tensip zaptı",
        "dekont" => "Reddiyat dekontu",
        "kabul" => "Kabul",
        "kismen" => "Kısmen kabul",
        "ret" => "Ret",
        "resen" => "Resen",
        "elle" => "Elle tamamlandı",
        _ => "(sonuçlanmadı)",
    }
}

/// Reddiyat dekontuyla sonuçlanan talep mi: yalnız borçlunun ödemelerinin hesaba aktarılması (kullanıcı kuralı
/// 08.12.2026; avans iadesi dekontla sonuçlanmış sayılmaz).
fn hesaba_aktarma_mi(aciklama: &str) -> bool {
    let a = aciklama.to_lowercase();
    a.contains("hesaba aktar")
}

/// `g` gününden sonra `n` iş günü (cumartesi / pazar atlanır; resmî tatil sayılmaz).
fn is_gunu_ekle(g: NaiveDate, n: i64) -> NaiveDate {
    let mut x = g;
    let mut kalan = n;
    while kalan > 0 {
        x += Duration::days(1);
        if !matches!(x.weekday(), Weekday::Sat | Weekday::Sun) {
            kalan -= 1;
        }
    }
    x
}

/// Bekleyen talebin grubu.
fn grup_bul(talep: Option<NaiveDate>, son: Option<NaiveDate>, ozel: Option<&'static str>, bugun: NaiveDate) -> &'static str {
    if talep.is_some_and(|t| (bugun - t).num_days() > ESKI_BEKLEYIS_GUN) {
        return "eski";
    }
    if let Some(o) = ozel {
        return o;
    }
    match son {
        Some(s) if s < bugun => "gecikti",
        _ => "bekliyor",
    }
}

/// Bir talep satırının bilgileri.
struct Talep<'a> {
    dosya: i64,
    d: &'a DosyaBilgi,
    zincir: i64,
    kalem: String,
    tur_metni: String,
    konu: Hucre,
    talep: Option<NaiveDate>,
    son: Option<NaiveDate>,
    kaynak: &'static str,
    kaynak_h: Hucre,
    /// Bekleyen talebin grubu (sonuç yoksa).
    bekleyen: &'static str,
    anahtar: String,
    /// Kendiliğinden sonuç (tensip / dekont / karar) ve günü.
    oto: Option<(&'static str, NaiveDate)>,
    gonderen: String,
    /// Talebin ve sonucunun evrak numaraları, gönderim kaydı (günlük iş raporu için).
    talep_evrak: Option<i32>,
    sonuc_evrak: Option<i32>,
    gonderim: Option<i64>,
}

/// Satırları kuran ortak bilgiler.
struct Kurucu {
    bugun: NaiveDate,
    /// Sonuçlanan / tamamlanan satırların görüneceği ilk sonuç günü.
    sonuc_bas: NaiveDate,
    /// Elle tamamlananlar: anahtar → (gün, işaretleyen hesap).
    tamamlar: HashMap<String, (NaiveDate, String)>,
    /// Hesap → görünen ad (büro kullanıcıları).
    adlar: HashMap<String, String>,
}

impl Kurucu {
    fn ad(&self, hesap: &str) -> String {
        let h = hesap.trim();
        if h.is_empty() {
            return String::new();
        }
        match self.adlar.get(h).map(|a| a.trim()).filter(|a| !a.is_empty()) {
            Some(a) => a.to_string(),
            None => h.split('@').next().unwrap_or(h).to_string(),
        }
    }

    /// Satır; sonuçlanmış / tamamlanmış ve sonuç günü görünme süresinden eskiyse `None`.
    fn satir(&self, t: Talep) -> Option<Satir> {
        let bugun = self.bugun;
        let elle = self.tamamlar.get(&t.anahtar);
        // Kendiliğinden sonuçlanan "Sonuçlandı"; yalnız elle işaretlenen "Elle tamamlandı" (oradan geri alınır).
        let (grup, sonuc): (&'static str, Option<(&'static str, NaiveDate)>) = match (t.oto, elle) {
            (Some(o), _) => ("sonuc", Some(o)),
            (None, Some((g, _))) => ("tamam", Some(("elle", *g))),
            (None, None) => (t.bekleyen, None),
        };
        if sonuc.is_some_and(|(_, g)| g < self.sonuc_bas) {
            return None;
        }
        let gecikti = grup == "gecikti";
        let gecen = match (t.talep, sonuc) {
            (Some(ta), Some((_, sg))) => {
                let n = (sg - ta).num_days().max(0);
                Hucre { metin: format!("{n} gün"), sayi: Some(n), ..Hucre::default() }.ek("Talepten sonuca geçen gün.")
            }
            (Some(ta), None) => {
                let n = (bugun - ta).num_days().max(0);
                Hucre { metin: format!("{n} gün"), sayi: Some(n), ton: if gecikti { "kritik" } else { "" }, ..Hucre::default() }
            }
            _ => Hucre::default(),
        };
        let son_h = Hucre::tarih(t.son).ton(if gecikti { "kritik" } else { "" }).ek(format!("Tensip zaptı için beklenen süre {KARAR_IS_GUNU} iş günü."));
        let kontrol = Hucre::tarih(t.d.kontrol).ek("Dosyanın evrak listesinin UYAP'tan son alındığı gün. Tensip zaptı ancak evrak listesi alınınca görünür.");
        let mut k = t.kaynak_h;
        k.deger = vec![t.kaynak.to_string()];
        let sonuc_h = match sonuc {
            Some((kod, _)) => Hucre::kodlu(sonuc_etiketi(kod), kod).ton(match kod {
                "ret" => "kritik",
                "kismen" => "uyari",
                _ => "iyi",
            }),
            None => Hucre { deger: vec![String::new()], ..Hucre::default() },
        };
        let sonuc_gunu = Hucre::tarih(sonuc.map(|(_, g)| g));
        let gonderen = if t.gonderen.is_empty() {
            Hucre::default().ek("Gönderen bilinmiyor: talep UYAP'a programın dışından gönderilmiş ya da gönderim kaydı eşlenemedi.")
        } else {
            Hucre::metin(self.ad(&t.gonderen)).ek(t.gonderen.clone())
        };
        let tamamlayan = match elle {
            Some((g, h)) if !h.trim().is_empty() => Hucre::metin(self.ad(h)).ek(format!("{} tarihinde elle tamamlandı olarak işaretledi.", crate::icra_haciz_liste::gy(*g))),
            Some(_) => Hucre::default().ek("Elle işaretlendi; işaretleyen kaydedilmemiş."),
            None => Hucre::default(),
        };
        let mut alan = vec![Hucre::default(); SUTUNLAR.len()];
        alan[sutun_sirasi("tur")] = Hucre::kodlu(t.tur_metni, &t.kalem);
        alan[sutun_sirasi("konu")] = t.konu;
        alan[sutun_sirasi("talep_gunu")] = Hucre::tarih(t.talep);
        alan[sutun_sirasi("gecen")] = gecen;
        alan[sutun_sirasi("son")] = son_h;
        alan[sutun_sirasi("sonuc")] = sonuc_h;
        alan[sutun_sirasi("sonuc_gunu")] = sonuc_gunu;
        alan[sutun_sirasi("gonderen")] = gonderen;
        alan[sutun_sirasi("tamamlayan")] = tamamlayan;
        alan[sutun_sirasi("kaynak")] = k;
        alan[sutun_sirasi("kontrol")] = kontrol;
        let d = t.d;
        let bag = TalepBag {
            talep_evrak: t.talep_evrak,
            sonuc_evrak: if grup == "sonuc" { t.sonuc_evrak } else { None },
            gonderim: t.gonderim,
            gonderen_hesap: t.gonderen.trim().to_string(),
            tamamlayan_hesap: elle.map(|(_, h)| h.trim().to_string()).unwrap_or_default(),
        };
        Some(Satir {
            bag: Some(Box::new(bag)),
            zincir: t.zincir,
            dosya: t.dosya,
            birim: d.birim.clone(),
            dosya_no: d.dosya_no.clone(),
            yil: d.yil,
            sira_no: d.sira_no,
            acilis: d.acilis,
            alacaklilar: d.alacaklilar.clone(),
            borclular: d.borclular.clone(),
            kume: kume_bul(&d.birim),
            istek: d.istek,
            tg: tur_grubu(&t.kalem),
            tur: t.kalem,
            grup,
            alan,
            ilk_gun: t.talep,
            anahtar: t.anahtar,
            avukatlar: Vec::new(),
            avukat_ad: String::new(),
        })
    }
}

/// Programdan / vekil sunucudan gönderim kaydı.
struct Gonderim {
    id: i64,
    dosya: i64,
    kalem: String,
    konu: String,
    gun: NaiveDate,
    sonuc: String,
    mesaj: String,
    konu_anahtari: String,
    yazan: String,
}

impl Gonderim {
    /// Haciz talebi mi (evrak listesinde "… Haciz Talebi" olarak görünür).
    fn haciz_mi(&self) -> bool {
        match self.kalem.as_str() {
            "talep" => false,
            "portal" => self.konu_anahtari == "0",
            _ => true,
        }
    }
}

/// Haciz zincirine bağlanmamış tensip zaptı (genel / tebligat talebinin sonucu olabilir).
#[derive(Debug, Clone)]
struct GenelTensip {
    gun: NaiveDate,
    /// kabul | ret | kismen | resen | tensip (karar açıklamada yazmıyor).
    karar: &'static str,
    /// Ekindeki ilişkili talebin adının kökleri (boş: ek yok / talep adı yazmıyor).
    kokler: Vec<String>,
    kullanildi: bool,
    /// Birim evrak numarası.
    no: i32,
}

impl GenelTensip {
    /// Ekinde haciz kalemi yazan (haciz talebinin) tensip `None`.
    fn kur(gun: NaiveDate, aciklama: &str, ek_adlari: &[String]) -> Option<GenelTensip> {
        let mut ad = String::new();
        for ek in ek_adlari {
            let Some((tur, ayrinti, kalemler)) = crate::icra_haciz_evrak::tensip_eki(ek) else { continue };
            if !kalemler.is_empty() {
                return None;
            }
            // "Genel Haciz Talebi" bütün portal taleplerinin ortak adıdır: talebi ayrıntı söyler.
            let genel = crate::icra_tebligat::tr_kucuk(&tur).trim() == "genel haciz talebi";
            ad = if genel { ayrinti } else { format!("{tur} {ayrinti}") };
            break;
        }
        let karar = match crate::icra_haciz_evrak::karar_kodu(aciklama) {
            "belirsiz" => "tensip",
            k => k,
        };
        Some(GenelTensip { gun, karar, kokler: kokler(&ad), kullanildi: false, no: 0 })
    }
}

/// Talep adının karşılaştırma kökleri: Türkçe küçük harf, 4 harften uzun sözcüklerin ilk 5 harfi; ortak sözcükler
/// ("talebi", "genel" …) atılır. "Haciz Kaldırma Talebi" → haciz, kaldi; "Dosyanın İşlemden Kaldırılması" → dosya,
/// islem, kaldi.
fn kokler(ad: &str) -> Vec<String> {
    const ORTAK: [&str; 6] = ["taleb", "talep", "genel", "ilisk", "karar", "tensi"];
    let k = crate::icra_tebligat::tr_kucuk(ad);
    let mut out: Vec<String> = Vec::new();
    for s in k.split(|c: char| !c.is_alphanumeric()).filter(|s| s.chars().count() >= 4) {
        let kok: String = s.chars().take(5).collect();
        if !ORTAK.contains(&kok.as_str()) && !out.contains(&kok) {
            out.push(kok);
        }
    }
    out
}

/// Genel talebi (gün, açıklama) talepten sonra (aynı gün dahil) gelen kullanılmamış bir tensibe bağlar. Önce ekindeki
/// talep adı açıklamayla en çok kök paylaşan tensip (eşitlikte en eskisi); yoksa ekinde talep adı yazmayan en eski
/// tensip. Açıklamada karşılaştırılacak sözcük yoksa en eski tensip (eski davranış). Sıraya göre bağlamak yanlış
/// sonuç veriyordu (09.12.2026, kullanıcı: reddedilen talep "Sonuçlandı"ya düşmüyor, sonucu "Ret" görünmüyor): haciz
/// kaldırma talebinin reddi, ondan önce gönderilmiş başka bir talebe bağlanabiliyordu.
fn tensip_bagla(l: &mut [GenelTensip], gun: NaiveDate, aciklama: &str) -> Option<(&'static str, NaiveDate, i32)> {
    tensip_bagla_ile(l, gun, aciklama, false)
}

/// `yalniz_adla`: yalnız ekindeki talep adı talebin konusuyla eşleşen tensibe bağlar. Evrak listesinde görülmemiş,
/// programdan gönderilen talep için: tahmine dayalı bağ kurulmaz.
fn tensip_bagla_ile(l: &mut [GenelTensip], gun: NaiveDate, aciklama: &str, yalniz_adla: bool) -> Option<(&'static str, NaiveDate, i32)> {
    let talep = kokler(aciklama);
    if yalniz_adla && talep.is_empty() {
        return None;
    }
    let adaylar = || l.iter().enumerate().filter(|(_, t)| !t.kullanildi && t.gun >= gun);
    let puan = |t: &GenelTensip| t.kokler.iter().filter(|k| talep.contains(k)).count();
    let secilen = if talep.is_empty() {
        adaylar().map(|(i, _)| i).next()
    } else {
        let mut en: Option<(usize, usize)> = None;
        for (i, t) in adaylar() {
            let p = puan(t);
            if p > 0 && en.is_none_or(|(_, ep)| p > ep) {
                en = Some((i, p));
            }
        }
        en.map(|(i, _)| i).or_else(|| if yalniz_adla { None } else { adaylar().find(|(_, t)| t.kokler.is_empty()).map(|(i, _)| i) })
    }?;
    let t = &mut l[secilen];
    t.kullanildi = true;
    Some((t.karar, t.gun, t.no))
}

/// Taleplerim satırları. `hamlar`: kapsamdaki haciz zincirleri; `dosyalar`: listede gösterilebilen dosyalar.
/// `ek_bas`: sonuçlananların görünme süresi bundan eskiye uzansın (rapor aralığının ilk günü).
/// `yalniz_bizim`: alacaklı vekili görünmediğimiz dosyalar; bunlarda yalnız bizim gönderdiğimiz (gönderim kaydı olan ya
/// da ona eşlenen) talepler gösterilir.
pub fn satirlar<C: GenericClient>(
    c: &mut C,
    hamlar: &[Ham],
    dosyalar: &HashMap<i64, DosyaBilgi>,
    bugun: NaiveDate,
    ek_bas: Option<NaiveDate>,
    yalniz_bizim: &HashSet<i64>,
) -> Result<Vec<Satir>, String> {
    let mut out = Vec::new();
    let idler: Vec<i64> = dosyalar.keys().copied().collect();
    if idler.is_empty() {
        return Ok(out);
    }
    let pencere = bugun - Duration::days(sonuc_gunu_oku(c)?);
    let sonuc_bas = ek_bas.map_or(pencere, |e| e.min(pencere));
    let tamamlar = c
        .query("SELECT anahtar, (zaman AT TIME ZONE 'Europe/Istanbul')::date, yazan FROM talep_tamam WHERE dosya_id = ANY($1)", &[&idler])
        .map_err(hata)?
        .iter()
        .map(|r| (r.get::<_, String>(0), (r.get::<_, NaiveDate>(1), r.get::<_, String>(2))))
        .collect();
    let adlar = c.query("SELECT hesap_adi, ad FROM kullanici", &[]).map_err(hata)?.iter().map(|r| (r.get::<_, String>(0), r.get::<_, String>(1))).collect();
    let k = Kurucu { bugun, sonuc_bas, tamamlar, adlar };

    // Dosyaların portal talepleri (gün, evrak no, haciz mi): programdan gönderilenin UYAP'ta görülüp görülmediği ve
    // gönderenin eşlenmesi için.
    let mut portal_evrak: HashMap<i64, Vec<(NaiveDate, i32, bool)>> = HashMap::new();
    for r in c
        .query(
            "SELECT dosya_id, evrak_tarihi::date, birim_evrak_no, evrak_turu ILIKE '%haciz%' FROM evrak
              WHERE dosya_id = ANY($1) AND evrak_turu ILIKE 'Avukat Portal%' AND evrak_tarihi IS NOT NULL
              ORDER BY evrak_tarihi, birim_evrak_no",
            &[&idler],
        )
        .map_err(hata)?
    {
        portal_evrak.entry(r.get(0)).or_default().push((r.get(1), r.get(2), r.get(3)));
    }
    let gonderimler: Vec<Gonderim> = c
        .query(
            "SELECT id, dosya_id, kalem, konu, (zaman AT TIME ZONE 'Europe/Istanbul')::date, sonuc, mesaj, konu_anahtari, yazan FROM haciz_talebi_gonderim
              WHERE dosya_id = ANY($1) AND sonuc IN ('gonderildi', 'belirsiz') ORDER BY zaman, id",
            &[&idler],
        )
        .map_err(hata)?
        .iter()
        .map(|r| Gonderim {
            id: r.get(0),
            dosya: r.get(1),
            kalem: r.get(2),
            konu: r.get(3),
            gun: r.get(4),
            sonuc: r.get(5),
            mesaj: r.get(6),
            konu_anahtari: r.get(7),
            yazan: r.get(8),
        })
        .collect();
    // Gönderen: gönderim kaydı, aynı türden (haciz / haciz dışı) ve ESLESME_GUN içinde gelen ilk eşlenmemiş portal talebine.
    let mut gonderen: HashMap<(i64, i32), (String, String, Option<i64>)> = HashMap::new();
    for g in gonderimler.iter().filter(|g| !g.yazan.trim().is_empty()) {
        let Some(l) = portal_evrak.get(&g.dosya) else { continue };
        if let Some((_, no, _)) = l.iter().find(|(gun, no, haciz)| *gun >= g.gun && (*gun - g.gun).num_days() <= ESLESME_GUN && *haciz == g.haciz_mi() && !gonderen.contains_key(&(g.dosya, *no))) {
            gonderen.insert((g.dosya, *no), (g.yazan.clone(), g.konu.trim().to_string(), Some(g.id)));
        }
    }
    let gonderim_bul = |dosya: i64, no: Option<i32>| no.and_then(|n| gonderen.get(&(dosya, n)).cloned()).unwrap_or_default();

    // 1) Portal haciz talebi zincirleri.
    for h in hamlar.iter().filter(|h| h.kaynak == "portal") {
        let Some(d) = dosyalar.get(&h.dosya) else { continue };
        let konular: Vec<String> = h.ayrinti["konular"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
        let (yazan, gonderim_konusu, gonderim) = gonderim_bul(h.dosya, h.talep_no);
        if yazan.is_empty() && yalniz_bizim.contains(&h.dosya) {
            continue;
        }
        // Konu belgeden okunmadıysa gönderim kaydındaki (programın / portalın gönderdiği) konu.
        let konu = if !konular.is_empty() {
            Hucre::metin(konular.join(" · ")).ek(konular.join("\n"))
        } else if !gonderim_konusu.is_empty() {
            Hucre::metin(gonderim_konusu.clone()).ek(format!("{gonderim_konusu}\nKonu gönderim kaydından (talep belgesi henüz okunmadı)."))
        } else {
            Hucre::default().ek("Talebin konusu okunmadı.")
        };
        let son = if h.bekleme.as_deref() == Some("karar") { h.bek_son } else { h.talep.map(|t| is_gunu_ekle(t, KARAR_IS_GUNU)) };
        let karar = h.karar.as_deref().filter(|k| *k != "belirsiz");
        let oto = karar.and_then(|kr| {
            let kod = match kr {
                "kabul" => "kabul",
                "kismen" => "kismen",
                "ret" => "ret",
                "resen" => "resen",
                _ => "tensip",
            };
            h.karar_gunu.or(h.talep).map(|g| (kod, g))
        });
        let belirsiz = h.karar.as_deref() == Some("belirsiz");
        let kaynak_h = Hucre::metin(kaynak_etiketi("uyap")).ek(if oto.is_some() {
            "Portal haciz talebi evrak listesinde; kararı tensip zaptından okundu."
        } else if belirsiz {
            "Talepten sonra bir tensip zaptı var ama eki okunamadığı için bu talebe ait olup olmadığı bilinmiyor."
        } else {
            "Portal haciz talebi evrak listesinde; tensip zaptı henüz yok."
        });
        out.extend(k.satir(Talep {
            dosya: h.dosya,
            d,
            zincir: h.id,
            kalem: h.kalem.clone(),
            tur_metni: format!("{} haczi", tur_adi(&h.kalem)),
            konu,
            talep: h.talep,
            son,
            kaynak: "uyap",
            kaynak_h,
            bekleyen: grup_bul(h.talep, son, belirsiz.then_some("belirsiz"), bugun),
            anahtar: format!("z:{}:{}:{}", h.dosya, h.talep_no.unwrap_or(0), h.kalem),
            oto,
            gonderen: yazan,
            talep_evrak: h.talep_no,
            // Zincirin tensibi `haciz_zincir.tensip_evrak_no`dadır (Ham taşımaz): rapor oradan okur.
            sonuc_evrak: None,
            gonderim,
        }));
    }

    // 2) Genel / tebligat portal talepleri ve haciz zincirine bağlanmamış tensipler.
    // Tensibin kararı açıklamasında ("Karar/ Red"), ilişkili talep ekinin adında yazar (evrak listesinden; belge
    // indirilmez). Ekinde haciz kalemi yazan tensip haciz talebinindir: genel talebe bağlanmaz.
    let mut tensipler: HashMap<i64, Vec<GenelTensip>> = HashMap::new();
    for r in c
        .query(
            "SELECT e.dosya_id, e.evrak_tarihi::date, coalesce(e.aciklama, ''), e.ekler, e.birim_evrak_no FROM evrak e
              WHERE e.dosya_id = ANY($1) AND e.evrak_turu ILIKE 'Tensip%' AND e.evrak_tarihi IS NOT NULL
                AND NOT EXISTS (SELECT 1 FROM haciz_zincir z WHERE z.dosya_id = e.dosya_id AND z.tensip_evrak_no = e.birim_evrak_no)
              ORDER BY e.evrak_tarihi, e.birim_evrak_no",
            &[&idler],
        )
        .map_err(hata)?
    {
        let ekler: Option<Value> = r.get(3);
        let ek_adlari: Vec<String> =
            ekler.as_ref().and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k["ad"].as_str()).map(str::to_string).collect()).unwrap_or_default();
        let Some(mut t) = GenelTensip::kur(r.get(1), &r.get::<_, String>(2), &ek_adlari) else { continue };
        t.no = r.get(4);
        tensipler.entry(r.get(0)).or_default().push(t);
    }
    // Reddiyat banka ödeme dekontları (hesaba aktarma taleplerinin sonucu).
    let mut dekontlar: HashMap<i64, Vec<(NaiveDate, bool, i32)>> = HashMap::new();
    for r in c
        .query(
            "SELECT dosya_id, evrak_tarihi::date, birim_evrak_no FROM evrak
              WHERE dosya_id = ANY($1) AND evrak_turu ILIKE 'Reddiyat Banka%Dekont%' AND evrak_tarihi IS NOT NULL
              ORDER BY evrak_tarihi, birim_evrak_no",
            &[&idler],
        )
        .map_err(hata)?
    {
        dekontlar.entry(r.get(0)).or_default().push((r.get(1), false, r.get(2)));
    }
    let bagla = |l: Option<&mut Vec<(NaiveDate, bool, i32)>>, gun: NaiveDate| -> Option<(NaiveDate, i32)> {
        let t = l?.iter_mut().find(|(g, kullanildi, _)| !kullanildi && *g >= gun)?;
        t.1 = true;
        Some((t.0, t.2))
    };
    for r in c
        .query(
            "SELECT dosya_id, evrak_turu, aciklama, evrak_tarihi::date, birim_evrak_no FROM evrak
              WHERE dosya_id = ANY($1) AND evrak_turu ILIKE 'Avukat Portal%' AND evrak_turu NOT ILIKE '%haciz%' AND evrak_tarihi IS NOT NULL
              ORDER BY evrak_tarihi, birim_evrak_no",
            &[&idler],
        )
        .map_err(hata)?
    {
        let (dosya, tur, aciklama, gun, no): (i64, String, String, NaiveDate, i32) = (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4));
        let Some(d) = dosyalar.get(&dosya) else { continue };
        let (gonderen, _, gonderim) = gonderim_bul(dosya, Some(no));
        if gonderen.is_empty() && yalniz_bizim.contains(&dosya) {
            continue;
        }
        let mut sonuc: Option<(&'static str, NaiveDate, i32)> = None;
        if hesaba_aktarma_mi(&aciklama) {
            sonuc = bagla(dekontlar.get_mut(&dosya), gun).map(|(g, n)| ("dekont", g, n));
        }
        if sonuc.is_none() {
            sonuc = tensipler.get_mut(&dosya).and_then(|l| tensip_bagla(l, gun, &aciklama));
        }
        let oto = sonuc.map(|(kod, g, _)| (kod, g));
        let ad = tur.trim().trim_start_matches("Avukat Portal").trim().to_string();
        let ad = if ad.is_empty() { "Genel talep".to_string() } else { ad };
        let son = Some(is_gunu_ekle(gun, KARAR_IS_GUNU));
        let konu = if aciklama.trim().is_empty() { Hucre::default() } else { Hucre::metin(aciklama.trim()).ek(aciklama.trim()) };
        let kaynak_h = Hucre::metin(kaynak_etiketi("uyap")).ek(match oto {
            Some(("dekont", _)) => "Portal talebi evrak listesinde; sonrasında reddiyat banka ödeme dekontu geldi.",
            Some(("tensip", _)) => "Portal talebi evrak listesinde; sonrasında gelen tensip zaptına bağlandı (kararı evrak listesinde yazmıyor).",
            Some(_) => "Portal talebi evrak listesinde; sonrasında gelen tensip zaptına bağlandı, kararı tensibin açıklamasından.",
            None => "Portal talebi evrak listesinde; sonrasında bağlanabilecek bir tensip zaptı yok.",
        });
        out.extend(k.satir(Talep {
            dosya,
            d,
            zincir: 0,
            kalem: "genel".into(),
            tur_metni: ad,
            konu,
            talep: Some(gun),
            son,
            kaynak: "uyap",
            kaynak_h,
            bekleyen: grup_bul(Some(gun), son, None, bugun),
            anahtar: format!("e:{dosya}:{no}"),
            oto,
            gonderen,
            talep_evrak: Some(no),
            sonuc_evrak: sonuc.map(|(_, _, n)| n),
            gonderim,
        }));
    }

    // 3) Programdan gönderilen, UYAP evrak listesinde henüz görülmeyen talepler.
    for g in &gonderimler {
        let Some(d) = dosyalar.get(&g.dosya) else { continue };
        if portal_evrak.get(&g.dosya).is_some_and(|l| l.iter().any(|(gun, _, _)| *gun >= g.gun)) {
            continue;
        }
        // Daire talebi aynı gün karara bağlayınca talep evrak listesinde ayrı satır olarak görünmeyebilir; yalnız
        // tensibin ekinde ("Kararla İlişkili Tensip - Genel Haciz Talebi-<talep adı>") yazar (10.12.2026, kullanıcı: İİK
        // 121 yetki talebinin ret tensibi Taleplerim'e yansımadı). Haciz dışı talep, ekindeki ad konusuyla eşleşen
        // tensibe bağlanır.
        let sonuc = if g.haciz_mi() { None } else { tensipler.get_mut(&g.dosya).and_then(|l| tensip_bagla_ile(l, g.gun, &g.konu, true)) };
        // Portaldan gönderilen (vekil sunucuda yakalanan, `portal_talep`): talep grubu konu_anahtari'nda.
        let portal = g.kalem == "portal";
        let tur_metni = if portal {
            crate::portal_talep::grup_turu(&g.konu_anahtari).to_string()
        } else if g.kalem == "talep" {
            "Genel talep".to_string()
        } else {
            format!("{} haczi", tur_adi(&g.kalem))
        };
        let kalem = if g.kalem == "talep" || portal { "genel".to_string() } else { g.kalem.clone() };
        let mut konu_h = if g.konu.trim().is_empty() { Hucre::default() } else { Hucre::metin(g.konu.trim()).ek(g.konu.trim()) };
        if g.sonuc == "belirsiz" {
            konu_h = konu_h.ek(format!("Gönderimin UYAP'a ulaştığı kesin değil{}.", if g.mesaj.trim().is_empty() { String::new() } else { format!(" ({})", g.mesaj.trim()) }));
        }
        let ek = if sonuc.is_some() {
            "Talep evrak listesinde ayrı satır olarak görünmüyor; ekinde bu talebin adı yazan tensip zaptına bağlandı, kararı tensibin açıklamasından."
        } else if d.kontrol.is_some_and(|k| k >= g.gun) {
            "Evrak listesi gönderimden sonra alındı ama talep görünmüyor: UYAP'ta kontrol edin."
        } else {
            "Evrak listesi gönderimden sonra alınmadı: “Talep sonuçları…” ya da dosya penceresinde “Dosyayı UYAP'tan al”."
        };
        let son = Some(is_gunu_ekle(g.gun, KARAR_IS_GUNU));
        let kaynak = if sonuc.is_some() { "tensip" } else if portal { "portal" } else { "program" };
        out.extend(k.satir(Talep {
            dosya: g.dosya,
            d,
            zincir: 0,
            kalem,
            tur_metni,
            konu: konu_h,
            talep: Some(g.gun),
            son,
            kaynak,
            kaynak_h: Hucre::metin(kaynak_etiketi(kaynak)).ek(ek),
            bekleyen: grup_bul(Some(g.gun), son, Some("gorulmedi"), bugun),
            anahtar: format!("g:{}", g.id),
            oto: sonuc.map(|(kod, gun, _)| (kod, gun)),
            gonderen: g.yazan.clone(),
            talep_evrak: None,
            sonuc_evrak: sonuc.map(|(_, _, n)| n),
            gonderim: Some(g.id),
        }));
    }
    Ok(out)
}

/// Taleplerim'i değiştiren kayıtların imzası (ekran birkaç saniyede bir sorar, değişince listeyi yeniler): son
/// gönderim kaydı, elle tamamlama işaretleri ve son alınan evrak listesi. Yalnız büro veritabanı; ucuz.
pub fn imza<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let r = c
        .query_one(
            "SELECT (SELECT coalesce(max(id), 0) FROM haciz_talebi_gonderim)::text || '-' ||
                    (SELECT count(*) FROM talep_tamam)::text || '-' ||
                    coalesce((SELECT max(zaman) FROM talep_tamam)::text, '') || '-' ||
                    coalesce((SELECT max(evrak_listesi_zamani) FROM dosya)::text, '')",
            &[],
        )
        .map_err(hata)?;
    Ok(json!({"imza": r.get::<_, String>(0)}))
}

// ── Personel raporu ─────────────────────────────────────────────────────────────────────────────

/// Rapor süzgeci: `rapor_bas` … `rapor_son` (gün dahil) ve `personel` (görünen ad; boşsa herkes).
#[derive(Debug, Clone)]
pub struct Rapor {
    pub bas: NaiveDate,
    pub son: NaiveDate,
    pub personel: String,
}

impl Rapor {
    pub fn oku(q: &HashMap<String, String>) -> Option<Rapor> {
        let gun = |a: &str| q.get(a).and_then(|v| crate::icra_veri::tarih::gun_coz(v));
        let bas = gun("rapor_bas")?;
        let son = gun("rapor_son").unwrap_or(bas).max(bas);
        Some(Rapor { bas, son, personel: q.get("personel").map(|p| p.trim().to_string()).unwrap_or_default() })
    }

    fn aralikta(&self, h: &Hucre) -> bool {
        let (b, s) = (i64::from(self.bas.num_days_from_ce()), i64::from(self.son.num_days_from_ce()));
        h.sayi.is_some_and(|n| n >= b && n <= s)
    }

    /// Satırın rapordaki işi: (gönderildi, sonuçlandı / tamamlandı). Personel seçiliyse gönderen ya da elle
    /// tamamlayan o kişi olmalı (kendiliğinden sonuçlanma personelin işi sayılmaz).
    pub fn isi(&self, s: &Satir) -> (bool, bool) {
        let a = |k: &str| &s.alan[sutun_sirasi(k)];
        let kim = |k: &str| self.personel.is_empty() || a(k).metin == self.personel;
        let gonderdi = self.aralikta(a("talep_gunu")) && kim("gonderen");
        let tamamladi = self.aralikta(a("sonuc_gunu")) && kim("tamamlayan");
        (gonderdi, tamamladi)
    }

    /// Excel'deki "Rapordaki iş" metni.
    pub fn is_metni(&self, s: &Satir) -> String {
        let (g, t) = self.isi(s);
        let sonuc = &s.alan[sutun_sirasi("sonuc")];
        let t_metni = if s.grup == "tamam" { "Elle tamamlandı".to_string() } else { format!("Sonuçlandı ({})", sonuc.metin) };
        match (g, t) {
            (true, true) => format!("Gönderildi · {t_metni}"),
            (true, false) => "Gönderildi".into(),
            (false, true) => t_metni,
            (false, false) => String::new(),
        }
    }
}

/// Satırlardaki personel adları (gönderen ve tamamlayan; sıralı, tekil).
pub fn personeller(satirlar: &[Satir]) -> Vec<String> {
    let mut l: Vec<String> = satirlar
        .iter()
        .flat_map(|s| [s.alan[sutun_sirasi("gonderen")].metin.clone(), s.alan[sutun_sirasi("tamamlayan")].metin.clone()])
        .filter(|a| !a.is_empty())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    l.sort_by_key(|a| crate::icra_dosyalar::tr_sira_anahtari(a));
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_gunu_ve_grup() {
        let g = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        // Cuma + 3 iş günü = çarşamba.
        assert_eq!(is_gunu_ekle(g(2026, 12, 4), 3), g(2026, 12, 9));
        let bugun = g(2026, 12, 10);
        assert_eq!(grup_bul(Some(g(2026, 12, 4)), Some(g(2026, 12, 9)), None, bugun), "gecikti");
        assert_eq!(grup_bul(Some(g(2026, 12, 9)), Some(g(2026, 12, 14)), None, bugun), "bekliyor");
        assert_eq!(grup_bul(Some(g(2026, 12, 9)), None, Some("gorulmedi"), bugun), "gorulmedi");
        assert_eq!(grup_bul(Some(g(2026, 9, 1)), None, Some("gorulmedi"), bugun), "eski");
    }

    #[test]
    fn hesaba_aktarma() {
        assert!(hesaba_aktarma_mi("Borçlu Tarafından Yapılan Ödemelerin Hesaba Aktarılması, "));
        assert!(!hesaba_aktarma_mi("Dosyadaki Avansın İadesi, "), "avans iadesi dekontla sonuçlanmış sayılmaz");
        assert!(!hesaba_aktarma_mi("Takibin Kesinleşmesi, "));
        assert!(!hesaba_aktarma_mi("İİK.121. Maddeye Göre Yetki Verilmesi, "));
    }

    fn tb(l: &mut [GenelTensip], gun: NaiveDate, a: &str) -> Option<(&'static str, NaiveDate)> {
        tensip_bagla(l, gun, a).map(|(k, g, _)| (k, g))
    }

    /// Genel talep tensibe ekindeki talep adıyla bağlanır; karar açıklamadan; haciz tensibi genel talebe bağlanmaz.
    #[test]
    fn genel_tensip_eslesme() {
        let g = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let ek = |s: &str| vec![format!("Kararla İlişkili Tensip - {s}")];
        assert!(GenelTensip::kur(g(1), "Karar/Kabul", &ek("Genel Haciz Talebi-Banka Haczi Talebi, ")).is_none());
        let mut l = vec![
            GenelTensip::kur(g(3), "Karar/Kabul", &ek("Genel Haciz Talebi-Takibin Kesinleşmesi")).unwrap(),
            GenelTensip::kur(g(4), "Karar/ Red", &ek("Haciz Kaldırma Talebi")).unwrap(),
            GenelTensip::kur(g(5), "Karar/ Red", &ek("Genel Haciz Talebi-Dosyanın İşlemden Kaldırılması")).unwrap(),
            GenelTensip::kur(g(6), "", &[]).unwrap(),
        ];
        // Sırayla bağlansaydı haciz kaldırma talebi 3 Aralık'taki kesinleşme tensibini (kabul) alırdı.
        assert_eq!(tb(&mut l, g(2), "Haciz Kaldırma Talebi, "), Some(("ret", g(4))));
        assert_eq!(tb(&mut l, g(2), "Dosyanın İşlemden Kaldırılması, "), Some(("ret", g(5))));
        assert_eq!(tb(&mut l, g(2), "Takibin Kesinleşmesi, "), Some(("kabul", g(3))));
        // Eşi olmayan talep, ekinde talep adı yazmayan tensibe (kararı bilinmiyor).
        assert_eq!(tb(&mut l, g(2), "Dosyadaki Avansın İadesi, "), Some(("tensip", g(6))));
        assert_eq!(tb(&mut l, g(2), "Takibin Kesinleşmesi, "), None);
        // Talepten önceki tensip bağlanmaz; açıklamasız talep en eskiye.
        let mut l = vec![GenelTensip::kur(g(1), "Karar/Kabul", &[]).unwrap(), GenelTensip::kur(g(8), "Karar/ Kısmen Kabul", &ek("Haciz Kaldırma Talebi")).unwrap()];
        assert_eq!(tb(&mut l, g(2), ""), Some(("kismen", g(8))));
    }

    /// Evrak listesinde görülmeyen, programdan gönderilen talep yalnız ekindeki adı eşleşen tensibe bağlanır.
    #[test]
    fn gorulmeyen_talep_adla_baglanir() {
        let g = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let ek = |s: &str| vec![format!("Kararla İlişkili Tensip - {s}")];
        let mut l = vec![
            GenelTensip::kur(g(9), "Karar/Kabul", &ek("Genel Haciz Talebi-103 Davetiyesinin Tebliğe Çıkartılması,")).unwrap(),
            GenelTensip::kur(g(9), "Karar/Red", &ek("Genel Haciz Talebi-İİK.121. Maddeye Göre Yetki Verilmesi,")).unwrap(),
            GenelTensip::kur(g(10), "", &[]).unwrap(),
        ];
        assert_eq!(tensip_bagla_ile(&mut l, g(9), "İİK.121. Maddeye Göre Yetki Verilmesi", true).map(|(k, d, _)| (k, d)), Some(("ret", g(9))));
        // Adı eşleşmeyen ya da konusu boş talep, ekinde ad yazmayan tensibe tahminle bağlanmaz.
        assert_eq!(tensip_bagla_ile(&mut l, g(9), "Dosyadaki Avansın İadesi", true), None);
        assert_eq!(tensip_bagla_ile(&mut l, g(9), "", true), None);
    }

    #[test]
    fn anahtar_bicimi() {
        assert!(anahtar_gecerli("z:12:345:maas"));
        assert!(anahtar_gecerli("e:12:9876"));
        assert!(anahtar_gecerli("g:77"));
        assert!(!anahtar_gecerli("x:1"));
        assert!(!anahtar_gecerli("z:1'; DROP"));
        assert!(!anahtar_gecerli(""));
    }

    #[test]
    fn sutun_duzeni() {
        for s in &SUTUNLAR {
            assert!(DUZEN.contains(&s.k), "{} düzende yok", s.k);
        }
    }
}
