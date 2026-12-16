//! Dava Takip Süreçleri: duruşmalar, süreler, kararlar ve önerilen işler (13.12.2026; şema 0053;
//! plan `docs/claude-notlar/planlar/dava-takip.md`).
//!
//! Kullanıcı kararları: hukuk, idari yargı ve ceza birlikte; dava işleri kendiliğinden kullanıcıya düşer ama onay
//! ister, elle de eklenir.
//!
//! - **Öneri**: duruşma ya da süre girilince dosyanın sorumlusuna `is_oneri` satırları düşer (gerçek iş değildir; iş
//!   listesinde sayılmaz). Onaylanınca `is_veri::gorev_ac` ile iş açılır; reddedilen yeniden önerilmez (`anahtar`).
//!   Duruşma tarihi ya da süre son günü değişince bekleyen öneri ve onaylanıp hâlâ açık olan iş birlikte kayar.
//! - **Süre**: başlangıç + kural (gün / hafta / ay); adli tatile denk gelirse tatil bitiminden itibaren kuraldaki gün
//!   kadar uzar; son gün hafta sonu ya da resmî tatilse sonraki iş günü. Kurallar `sure_kurali` tablosunda
//!   (düzenlenebilir; hazır değerler kullanıcı doğrulayana dek `dogrulandi = false`).
//! - **Sorumlu**: `dosya.sorumlu_id`; boşsa kaydı giren kişi.

use chrono::{Datelike, Duration, Months, NaiveDate, NaiveTime};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_durum::{sonraki_is_gunu, Tatiller};
use crate::is_veri::{self, Kisi, YeniGorev};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Dava sayılan yargı türleri (`dosya.yargi_turu`): ceza, hukuk, idari; 13.12.2026'dan CBS (soruşturma) ve arabuluculuk.
pub const DAVA_YARGI_TURLERI: &[(i16, &str)] = &[(1, "Hukuk"), (6, "İdari Yargı"), (0, "Ceza"), (3, "CBS"), (25, "Arabuluculuk")];

/// UYAP aramasındaki mahkeme türü kodu (`birimTuru2`; `yargiBirimleriSorgula_brd` `tablo` kodu). Birimde kayıtlı kod
/// dört haneliyse o (duruşma listesi ve dava listesi doğru kodu yazar); "099x" yargı grubu kodudur, aramada tutmaz
/// (15.12.2026 keşfi). Yoksa mahkeme adından: canlıda görülen kodlar (hukuk listesi ve duruşma listesindeki ceza
/// mahkemeleri). Bilinmiyorsa `None` (arama yapılmaz, kullanıcıya söylenir).
pub fn mahkeme_turu_kodu(kayitli: &str, mahkeme: &str) -> Option<String> {
    const BILINEN: &[&str] = &["0926", "0920", "0902", "7710", "7703", "0913", "0925", "0908", "0907", "0906", "0904", "0912", "0901", "0921", "0924", "7702"];
    let k = kayitli.trim();
    // Bilinen ya da geçerli görünen kod: aramada denenir (yanlışsa "dosya bulunamadı" der; dosyaya dokunulmaz).
    if BILINEN.contains(&k) || (k.len() == 4 && k.bytes().all(|b| b.is_ascii_digit()) && !k.starts_with("099")) {
        return Some(k.to_string());
    }
    // Türkçe büyük İ / I önce çevrilir (Rust "İ"yi "i̇" yapar); karşılaştırma noktasız: ı → i.
    let a = mahkeme.replace('İ', "i").replace('I', "ı").to_lowercase().replace('ı', "i");
    let var = |x: &str| a.contains(x);
    Some(String::from(match () {
        _ if var("bölge adliye") && var("hukuk dairesi") => "7703",
        _ if var("bölge adliye") && var("ceza dairesi") => "7702",
        _ if var("ağir ceza") => "0901",
        _ if var("asliye ceza") => "0921",
        _ if var("icra ceza") => "0924",
        _ if var("asliye ticaret") => "0902",
        _ if var("asliye hukuk") => "0920",
        _ if var("aile mahkemesi") => "0926",
        _ if var("sulh hukuk") => "0904",
        _ if var("iş mahkemesi") => "0908",
        _ if var("tüketici") => "0912",
        _ if var("icra hukuk") => "0925",
        _ if var("kadastro") => "0907",
        _ if var("fikri ve sinai") => "0913",
        _ => return None,
    }))
}

pub const DURUSMA_TURLERI: &[(&str, &str)] = &[
    ("durusma", "Duruşma"),
    ("on_inceleme", "Ön inceleme"),
    ("tahkikat", "Tahkikat"),
    ("sozlu", "Sözlü yargılama"),
    ("karar", "Karar duruşması"),
    ("kesif", "Keşif"),
    ("bilirkisi", "Bilirkişi incelemesi"),
    ("diger", "Diğer"),
];
pub const DURUSMA_DURUMLARI: &[(&str, &str)] =
    &[("bekliyor", "Bekliyor"), ("yapildi", "Yapıldı"), ("ertelendi", "Ertelendi"), ("dustu", "Düştü"), ("iptal", "İptal")];
pub const SURE_DURUMLARI: &[(&str, &str)] = &[("acik", "Açık"), ("yapildi", "Yerine getirildi"), ("gecti", "Geçti"), ("iptal", "İptal")];

/// Duruşma hazırlığı işi duruşmadan bu kadar gün önce (iş günü değilse önceki iş günü).
pub const HAZIRLIK_GUN_ONCE: i64 = 3;
/// Süre işi son günden bu kadar iş günü önce.
pub const SURE_IS_GUNU_ONCE: i64 = 2;

fn etiket(liste: &[(&str, &'static str)], k: &str) -> &'static str {
    liste.iter().find(|(a, _)| *a == k).map_or("", |(_, e)| *e)
}

fn gecerli(liste: &[(&str, &str)], k: &str) -> bool {
    liste.iter().any(|(a, _)| *a == k)
}

// ── Süre hesabı ─────────────────────────────────────────────────────────────────────────────────

/// Adli tatil aralığı (dahil).
pub type Aralik = (NaiveDate, NaiveDate);

/// Varsayılan adli tatil: 20 Temmuz – 31 Ağustos.
pub fn varsayilan_adli_tatil(yil: i32) -> Aralik {
    (NaiveDate::from_ymd_opt(yil, 7, 20).unwrap(), NaiveDate::from_ymd_opt(yil, 8, 31).unwrap())
}

/// Süre kuralı (hesap için gereken kısmı).
#[derive(Clone, Debug, PartialEq)]
pub struct Kural {
    pub miktar: i32,
    pub birim: String,
    pub adli_tatil_uzama_gun: Option<i32>,
}

/// Başlangıç + süre (iş günü ve adli tatil kaydırması öncesi). Ay eklemede ayın son günü aşılırsa son güne iner.
pub fn ham_son_gun(baslangic: NaiveDate, miktar: i32, birim: &str) -> Option<NaiveDate> {
    let n = i64::from(miktar);
    match birim {
        "gun" => baslangic.checked_add_signed(Duration::days(n)),
        "hafta" => baslangic.checked_add_signed(Duration::days(7 * n)),
        "ay" => baslangic.checked_add_months(Months::new(u32::try_from(miktar).ok()?)),
        _ => None,
    }
}

/// Sürenin son günü: ham son gün adli tatile denk gelirse tatil bitimi + uzama; sonra iş günü kaydırması.
pub fn son_gun_hesapla(baslangic: NaiveDate, k: &Kural, adli_tatil: &dyn Fn(i32) -> Aralik, tatiller: &Tatiller) -> Option<NaiveDate> {
    let mut gun = ham_son_gun(baslangic, k.miktar, &k.birim)?;
    if let Some(uzama) = k.adli_tatil_uzama_gun {
        let (bas, bit) = adli_tatil(gun.year());
        if gun >= bas && gun <= bit {
            gun = bit + Duration::days(i64::from(uzama));
        }
    }
    Some(sonraki_is_gunu(gun, tatiller))
}

/// Tarih iş günüyse kendisi, değilse ÖNCEKİ ilk iş günü (hatırlatma işleri geç kalmasın).
pub fn onceki_is_gunu(mut tarih: NaiveDate, tatiller: &Tatiller) -> NaiveDate {
    while !crate::icra_durum::is_gunu_mu(tarih, tatiller) {
        tarih -= Duration::days(1);
    }
    tarih
}

/// `n` iş günü öncesi.
pub fn is_gunu_once(mut tarih: NaiveDate, n: i64, tatiller: &Tatiller) -> NaiveDate {
    for _ in 0..n {
        tarih = onceki_is_gunu(tarih - Duration::days(1), tatiller);
    }
    tarih
}

/// Veritabanındaki adli tatil satırları (yıl → aralık); satırı olmayan yıl varsayılan.
pub fn adli_tatiller<C: GenericClient>(c: &mut C) -> Result<std::collections::HashMap<i32, Aralik>, String> {
    Ok(c.query("SELECT yil, baslangic, bitis FROM adli_tatil", &[])
        .map_err(hata)?
        .iter()
        .map(|r| (i32::from(r.get::<_, i16>(0)), (r.get(1), r.get(2))))
        .collect())
}

fn son_gun_db<C: GenericClient>(c: &mut C, baslangic: NaiveDate, k: &Kural) -> Result<NaiveDate, String> {
    let adli = adli_tatiller(c)?;
    let tatil = is_veri::resmi_tatiller(c)?;
    son_gun_hesapla(baslangic, k, &|y| adli.get(&y).copied().unwrap_or_else(|| varsayilan_adli_tatil(y)), &tatil)
        .ok_or_else(|| "Son gün hesaplanamadı.".to_string())
}

// ── Kurallar ve adli tatil ──────────────────────────────────────────────────────────────────────

pub fn kurallar<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    Ok(Value::Array(
        c.query(
            "SELECT id, yargi_turu, tur, ad, miktar, birim, adli_tatil_uzama_gun, aktif, dogrulandi, aciklama FROM sure_kurali
              ORDER BY array_position(ARRAY[1,6,0]::smallint[], yargi_turu), id",
            &[],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            json!({"id": r.get::<_, i64>(0), "yargi_turu": r.get::<_, i16>(1), "tur": r.get::<_, String>(2), "ad": r.get::<_, String>(3),
                   "miktar": r.get::<_, i16>(4), "birim": r.get::<_, String>(5), "adli_tatil_uzama_gun": r.get::<_, Option<i16>>(6),
                   "aktif": r.get::<_, bool>(7), "dogrulandi": r.get::<_, bool>(8), "aciklama": r.get::<_, String>(9)})
        })
        .collect(),
    ))
}

/// Kural ekler ya da günceller (`id` varsa). Kaydedilen kural doğrulanmış sayılır (kullanıcı baktı).
pub fn kural_kaydet<C: GenericClient>(c: &mut C, g: &Value) -> Result<i64, String> {
    let m = |k: &str| g[k].as_str().unwrap_or("").trim().to_string();
    let (ad, birim) = (m("ad"), m("birim"));
    let miktar = g["miktar"].as_i64().filter(|n| (1..=3650).contains(n)).ok_or("Süre 1 ile 3650 arasında olmalı.")? as i16;
    if ad.is_empty() {
        return Err("Kuralın adı boş olamaz.".into());
    }
    if !["gun", "hafta", "ay"].contains(&birim.as_str()) {
        return Err("Birim gün, hafta ya da ay olmalı.".into());
    }
    let uzama = g["adli_tatil_uzama_gun"].as_i64().map(|n| n.clamp(0, 60) as i16);
    let aktif = g["aktif"].as_bool().unwrap_or(true);
    let aciklama = m("aciklama");
    if let Some(id) = g["id"].as_i64() {
        let n = c
            .execute(
                "UPDATE sure_kurali SET ad = $2, miktar = $3, birim = $4, adli_tatil_uzama_gun = $5, aktif = $6, aciklama = $7,
                        dogrulandi = true, guncelleme = now() WHERE id = $1",
                &[&id, &ad, &miktar, &birim, &uzama, &aktif, &aciklama],
            )
            .map_err(hata)?;
        return if n == 1 { Ok(id) } else { Err("Kural bulunamadı.".into()) };
    }
    let yargi = g["yargi_turu"].as_i64().filter(|y| DAVA_YARGI_TURLERI.iter().any(|(k, _)| i64::from(*k) == *y)).ok_or("Yargı türü seçilmeli.")? as i16;
    let tur = m("tur");
    if !tur.chars().all(|c| c.is_ascii_lowercase() || c == '_') || !(2..=30).contains(&tur.len()) {
        return Err("Kural kodu küçük harf ve alt çizgiyle 2–30 karakter olmalı.".into());
    }
    c.query_one(
        "INSERT INTO sure_kurali (yargi_turu, tur, ad, miktar, birim, adli_tatil_uzama_gun, aktif, dogrulandi, aciklama)
         VALUES ($1, $2, $3, $4, $5, $6, $7, true, $8) RETURNING id",
        &[&yargi, &tur, &ad, &miktar, &birim, &uzama, &aktif, &aciklama],
    )
    .map(|r| r.get(0))
    .map_err(|e| if e.as_db_error().is_some_and(|d| d.constraint().is_some()) { "Bu yargı türünde aynı kodla kural var.".into() } else { hata(e) })
}

pub fn adli_tatil_kaydet<C: GenericClient>(c: &mut C, yil: i32, bas: NaiveDate, bit: NaiveDate) -> Result<(), String> {
    if bas.year() != yil || bit < bas {
        return Err("Adli tatil aynı yılın içinde olmalı ve bitişi başlangıçtan önce olmamalı.".into());
    }
    c.execute(
        "INSERT INTO adli_tatil (yil, baslangic, bitis) VALUES ($1, $2, $3) ON CONFLICT (yil) DO UPDATE SET baslangic = $2, bitis = $3",
        &[&(yil as i16), &bas, &bit],
    )
    .map_err(hata)?;
    Ok(())
}

// ── Dosya ve sorumlu ────────────────────────────────────────────────────────────────────────────

/// Dava dosyası mı (ceza, hukuk, idari) ve sorumlusu.
fn dava_dosyasi<C: GenericClient>(c: &mut C, dosya: i64) -> Result<(i16, Option<i64>), String> {
    let r = c.query_opt("SELECT yargi_turu, sorumlu_id FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.ok_or("Dosya bulunamadı.")?;
    let yargi: i16 = r.get(0);
    if !DAVA_YARGI_TURLERI.iter().any(|(k, _)| *k == yargi) {
        return Err("Bu dosya bir dava dosyası değil.".into());
    }
    Ok((yargi, r.get(1)))
}

pub fn sorumlu_ata<C: GenericClient>(c: &mut C, dosya: i64, sorumlu: Option<i64>) -> Result<(), String> {
    if c.execute("UPDATE dosya SET sorumlu_id = $2 WHERE id = $1", &[&dosya, &sorumlu]).map_err(hata)? != 1 {
        return Err("Dosya bulunamadı.".into());
    }
    Ok(())
}

// ── Önerilen işler ──────────────────────────────────────────────────────────────────────────────

struct Oneri<'a> {
    anahtar: String,
    dosya: i64,
    durusma: Option<i64>,
    sure: Option<i64>,
    sorumlu: Option<i64>,
    tur: &'a str,
    baslik: String,
    aciklama: String,
    son_tarih: NaiveDate,
    son_saat: Option<NaiveTime>,
    yer: String,
}

/// Öneriyi yazar ya da (aynı anahtar varsa) tarihini kaydırır: bekleyen öneri güncellenir, onaylanmış ve işi hâlâ
/// açık olanın işi kayar. Reddedilen dokunulmaz.
fn oneri_yaz<C: GenericClient>(c: &mut C, o: &Oneri) -> Result<(), String> {
    let r = c
        .query_opt("SELECT id, durum, gorev_id FROM is_oneri WHERE anahtar = $1", &[&o.anahtar])
        .map_err(hata)?;
    match r {
        None => {
            c.execute(
                "INSERT INTO is_oneri (anahtar, dosya_id, durusma_id, sure_id, sorumlu_id, tur, baslik, aciklama, son_tarih, son_saat, yer)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
                &[&o.anahtar, &o.dosya, &o.durusma, &o.sure, &o.sorumlu, &o.tur, &o.baslik, &o.aciklama, &o.son_tarih, &o.son_saat, &o.yer],
            )
            .map_err(hata)?;
        }
        Some(r) => {
            let (id, durum, gorev): (i64, String, Option<i64>) = (r.get(0), r.get(1), r.get(2));
            match durum.as_str() {
                "bekliyor" => {
                    c.execute(
                        "UPDATE is_oneri SET baslik = $2, aciklama = $3, son_tarih = $4, son_saat = $5, yer = $6 WHERE id = $1",
                        &[&id, &o.baslik, &o.aciklama, &o.son_tarih, &o.son_saat, &o.yer],
                    )
                    .map_err(hata)?;
                }
                "onaylandi" => {
                    c.execute(
                        "UPDATE is_oneri SET son_tarih = $2, son_saat = $3, yer = $4 WHERE id = $1",
                        &[&id, &o.son_tarih, &o.son_saat, &o.yer],
                    )
                    .map_err(hata)?;
                    if let Some(g) = gorev {
                        c.execute(
                            "UPDATE gorev SET son_tarih = $2, son_saat = $3, yer = $4, guncelleme = now()
                              WHERE id = $1 AND durum IN ('acik', 'devam')",
                            &[&g, &o.son_tarih, &o.son_saat, &o.yer],
                        )
                        .map_err(hata)?;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Kaynağı kalkan (duruşma iptal / süre yerine getirildi) bekleyen önerileri siler.
fn bekleyenleri_sil<C: GenericClient>(c: &mut C, onek: &str) -> Result<(), String> {
    c.execute("DELETE FROM is_oneri WHERE durum = 'bekliyor' AND anahtar LIKE $1 || '%'", &[&onek]).map_err(hata)?;
    Ok(())
}

pub(crate) fn durusma_onerileri<C: GenericClient>(c: &mut C, id: i64) -> Result<(), String> {
    let r = c
        .query_one(
            "SELECT u.dosya_id, u.tarih, u.saat, u.yer, u.tur, u.durum, coalesce(d.sorumlu_id, u.giren_id)
               FROM durusma u JOIN dosya d ON d.id = u.dosya_id WHERE u.id = $1",
            &[&id],
        )
        .map_err(hata)?;
    let (dosya, tarih, saat, yer, tur, durum): (i64, NaiveDate, Option<NaiveTime>, String, String, String) =
        (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5));
    let onek = format!("durusma:{id}:");
    if durum != "bekliyor" {
        return bekleyenleri_sil(c, &onek);
    }
    let sorumlu: Option<i64> = r.get(6);
    let tatil = is_veri::resmi_tatiller(c)?;
    let ad = etiket(DURUSMA_TURLERI, &tur);
    let gun = tarih.format("%d.%m.%Y").to_string();
    let saat_metni = saat.map(|s| format!(" {}", s.format("%H:%M"))).unwrap_or_default();
    let yer_metni = if yer.is_empty() { String::new() } else { format!(", {yer}") };
    let gorev_turu = if tur == "kesif" { "kesif" } else { "durusma" };
    let liste = [
        ("hazirlik", "is", format!("{ad} hazırlığı ({gun}{saat_metni})"), onceki_is_gunu(tarih - Duration::days(HAZIRLIK_GUN_ONCE), &tatil), None),
        ("gun", gorev_turu, ad.to_string(), tarih, saat),
        ("sonuc", "is", format!("{ad} sonucunu yaz ({gun})"), crate::icra_durum::ilk_is_gunu_sonrasi(tarih, &tatil), None),
    ];
    for (ek, gtur, baslik, son, son_saat) in liste {
        oneri_yaz(c, &Oneri {
            anahtar: format!("{onek}{ek}"), dosya, durusma: Some(id), sure: None, sorumlu, tur: gtur, baslik,
            aciklama: format!("{ad}: {gun}{saat_metni}{yer_metni}"), son_tarih: son, son_saat, yer: if ek == "gun" { yer.clone() } else { String::new() },
        })?;
    }
    Ok(())
}

fn sure_onerisi<C: GenericClient>(c: &mut C, id: i64) -> Result<(), String> {
    let r = c
        .query_one(
            "SELECT s.dosya_id, s.ad, coalesce(s.elle_son_gun, s.son_gun), s.durum, coalesce(d.sorumlu_id, s.giren_id)
               FROM dava_sure s JOIN dosya d ON d.id = s.dosya_id WHERE s.id = $1",
            &[&id],
        )
        .map_err(hata)?;
    let (dosya, ad, son, durum): (i64, String, NaiveDate, String) = (r.get(0), r.get(1), r.get(2), r.get(3));
    let onek = format!("sure:{id}:");
    if durum != "acik" {
        return bekleyenleri_sil(c, &onek);
    }
    let tatil = is_veri::resmi_tatiller(c)?;
    oneri_yaz(c, &Oneri {
        anahtar: format!("{onek}is"), dosya, durusma: None, sure: Some(id), sorumlu: r.get(4), tur: "is",
        baslik: format!("{ad} — son gün {}", son.format("%d.%m.%Y")),
        aciklama: format!("Sürenin son günü {}.", son.format("%d.%m.%Y")),
        son_tarih: is_gunu_once(son, SURE_IS_GUNU_ONCE, &tatil), son_saat: None, yer: String::new(),
    })
}

/// Bekleyen öneriler: kişinin (yönetici `hepsi` ile herkesinkini) görür.
pub fn oneriler<C: GenericClient>(c: &mut C, k: &Kisi, hepsi: bool) -> Result<Value, String> {
    let herkes = hepsi && k.yonetici;
    Ok(Value::Array(
        c.query(
            "SELECT o.id, o.dosya_id, o.tur, o.baslik, o.aciklama, o.son_tarih, to_char(o.son_saat, 'HH24:MI'), o.yer, o.sorumlu_id,
                    coalesce(u.ad, ''), b.ad, d.dosya_no, d.yargi_turu, o.durusma_id, o.sure_id
               FROM is_oneri o LEFT JOIN kullanici u ON u.id = o.sorumlu_id
               LEFT JOIN dosya d ON d.id = o.dosya_id LEFT JOIN birim b ON b.id = d.birim_id
              WHERE o.durum = 'bekliyor' AND ($1 OR o.sorumlu_id = $2 OR o.sorumlu_id IS NULL)
              ORDER BY o.son_tarih, o.son_saat NULLS LAST, o.id",
            &[&herkes, &k.id],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            json!({"id": r.get::<_, i64>(0), "dosya": r.get::<_, Option<i64>>(1), "tur": r.get::<_, String>(2), "baslik": r.get::<_, String>(3),
                   "aciklama": r.get::<_, String>(4), "son_tarih": r.get::<_, NaiveDate>(5).to_string(), "son_saat": r.get::<_, Option<String>>(6),
                   "yer": r.get::<_, String>(7), "sorumlu_id": r.get::<_, Option<i64>>(8), "sorumlu": r.get::<_, String>(9),
                   "birim": r.get::<_, Option<String>>(10), "dosya_no": r.get::<_, Option<String>>(11), "yargi_turu": r.get::<_, Option<i16>>(12),
                   "durusma": r.get::<_, Option<i64>>(13), "sure": r.get::<_, Option<i64>>(14)})
        })
        .collect(),
    ))
}

fn oneri_karar_yetkisi<C: GenericClient>(c: &mut C, id: i64, k: &Kisi) -> Result<postgres::Row, String> {
    let r = c
        .query_opt(
            "SELECT dosya_id, tur, baslik, aciklama, son_tarih, son_saat, yer, sorumlu_id, durum FROM is_oneri WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .map_err(hata)?
        .ok_or("Öneri bulunamadı.")?;
    if r.get::<_, String>(8) != "bekliyor" {
        return Err("Bu öneri için zaten karar verilmiş.".into());
    }
    let sorumlu: Option<i64> = r.get(7);
    if !k.yonetici && sorumlu.is_some_and(|s| s != k.id) {
        return Err("Bu öneri başka bir kişiye düşmüş.".into());
    }
    Ok(r)
}

/// Öneriyi onaylar: iş açılır. `duzen` ile başlık, son tarih, saat ve sorumlu değiştirilebilir.
pub fn oneri_onayla<C: GenericClient>(c: &mut C, k: &Kisi, id: i64, duzen: &Value, bugun: NaiveDate) -> Result<i64, String> {
    let mut tx = c.transaction().map_err(hata)?;
    let r = oneri_karar_yetkisi(&mut tx, id, k)?;
    let m = |a: &str| duzen[a].as_str().map(str::trim).filter(|s| !s.is_empty());
    let son_tarih = match m("son_tarih") {
        Some(t) => NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|_| "Son tarih geçersiz.")?,
        None => r.get(4),
    };
    let son_saat = match duzen.get("son_saat") {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(NaiveTime::parse_from_str(s.trim(), "%H:%M").map_err(|_| "Saat geçersiz.")?),
        Some(Value::String(_)) | Some(Value::Null) => None,
        _ => r.get(5),
    };
    let sorumlu = duzen["sorumlu_id"].as_i64().or(r.get(7)).or(Some(k.id));
    let y = YeniGorev {
        baslik: m("baslik").map(str::to_string).unwrap_or_else(|| r.get(2)),
        aciklama: r.get(3),
        tur: r.get(1),
        oncelik: 1,
        sorumlu_id: sorumlu,
        son_tarih: Some(son_tarih),
        son_saat,
        yer: r.get(6),
        dosya_id: r.get(0),
        konu: "dava".into(),
        ..Default::default()
    };
    let gorev = is_veri::gorev_ac(&mut tx, Some(k), &y, bugun)?;
    tx.execute(
        "UPDATE is_oneri SET durum = 'onaylandi', gorev_id = $2, karar_veren_id = $3, karar_zamani = now(), son_tarih = $4, son_saat = $5,
                sorumlu_id = $6 WHERE id = $1",
        &[&id, &gorev, &k.id, &son_tarih, &son_saat, &sorumlu],
    )
    .map_err(hata)?;
    tx.commit().map_err(hata)?;
    Ok(gorev)
}

pub fn oneri_reddet<C: GenericClient>(c: &mut C, k: &Kisi, id: i64) -> Result<(), String> {
    let mut tx = c.transaction().map_err(hata)?;
    oneri_karar_yetkisi(&mut tx, id, k)?;
    tx.execute("UPDATE is_oneri SET durum = 'reddedildi', karar_veren_id = $2, karar_zamani = now() WHERE id = $1", &[&id, &k.id])
        .map_err(hata)?;
    tx.commit().map_err(hata)
}

// ── Duruşmalar ──────────────────────────────────────────────────────────────────────────────────

fn tarih_al(g: &Value, k: &str) -> Result<Option<NaiveDate>, String> {
    match g[k].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map(Some).map_err(|_| format!("Tarih geçersiz: {s}")),
        None => Ok(None),
    }
}

fn saat_al(g: &Value, k: &str) -> Result<Option<NaiveTime>, String> {
    match g[k].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => NaiveTime::parse_from_str(s, "%H:%M").map(Some).map_err(|_| format!("Saat geçersiz: {s}")),
        None => Ok(None),
    }
}

fn metin(g: &Value, k: &str) -> String {
    g[k].as_str().unwrap_or("").trim().to_string()
}

/// Duruşma ekler (`id` yoksa) ya da günceller; önerileri yazar/kaydırır. Kimliği döner.
pub fn durusma_kaydet<C: GenericClient>(c: &mut C, k: &Kisi, g: &Value) -> Result<i64, String> {
    let mut tx = c.transaction().map_err(hata)?;
    let tarih = tarih_al(g, "tarih")?.ok_or("Duruşma tarihi seçilmeli.")?;
    let saat = saat_al(g, "saat")?;
    let tur = Some(metin(g, "tur")).filter(|t| !t.is_empty()).unwrap_or_else(|| "durusma".into());
    let durum = Some(metin(g, "durum")).filter(|t| !t.is_empty()).unwrap_or_else(|| "bekliyor".into());
    if !gecerli(DURUSMA_TURLERI, &tur) || !gecerli(DURUSMA_DURUMLARI, &durum) {
        return Err("Duruşma türü ya da durumu geçersiz.".into());
    }
    let (yer, sonuc, ara) = (metin(g, "yer"), metin(g, "sonuc"), metin(g, "ara_karar"));
    let id = if let Some(id) = g["id"].as_i64() {
        let n = tx
            .execute(
                "UPDATE durusma SET tarih = $2, saat = $3, yer = $4, tur = $5, durum = $6, sonuc = $7, ara_karar = $8, guncelleme = now()
                  WHERE id = $1",
                &[&id, &tarih, &saat, &yer, &tur, &durum, &sonuc, &ara],
            )
            .map_err(hata)?;
        if n != 1 {
            return Err("Duruşma bulunamadı.".into());
        }
        id
    } else {
        let dosya = g["dosya"].as_i64().ok_or("Dosya seçilmeli.")?;
        dava_dosyasi(&mut tx, dosya)?;
        tx.query_one(
            "INSERT INTO durusma (dosya_id, tarih, saat, yer, tur, durum, sonuc, ara_karar, giren_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
            &[&dosya, &tarih, &saat, &yer, &tur, &durum, &sonuc, &ara, &k.id],
        )
        .map_err(hata)?
        .get(0)
    };
    durusma_onerileri(&mut tx, id)?;
    tx.commit().map_err(hata)?;
    Ok(id)
}

pub fn durusma_sil<C: GenericClient>(c: &mut C, id: i64) -> Result<(), String> {
    // Bekleyen öneriler ON DELETE CASCADE ile gider; onaylanıp açılmış iş kalır (kullanıcı kapatır).
    if c.execute("DELETE FROM durusma WHERE id = $1", &[&id]).map_err(hata)? != 1 {
        return Err("Duruşma bulunamadı.".into());
    }
    Ok(())
}

// ── Süreler ─────────────────────────────────────────────────────────────────────────────────────

/// Süre ekler ya da günceller. Kural seçilirse son gün hesaplanır; `elle_son_gun` verilirse o geçerli.
pub fn sure_kaydet<C: GenericClient>(c: &mut C, k: &Kisi, g: &Value) -> Result<i64, String> {
    let mut tx = c.transaction().map_err(hata)?;
    let baslangic = tarih_al(g, "baslangic")?.ok_or("Sürenin başlangıç (tebliğ) tarihi seçilmeli.")?;
    let elle = tarih_al(g, "elle_son_gun")?;
    let durum = Some(metin(g, "durum")).filter(|t| !t.is_empty()).unwrap_or_else(|| "acik".into());
    if !gecerli(SURE_DURUMLARI, &durum) {
        return Err("Süre durumu geçersiz.".into());
    }
    let mevcut: Option<(i64, i16)> = match g["id"].as_i64() {
        Some(id) => {
            let r = tx
                .query_opt("SELECT s.dosya_id, d.yargi_turu FROM dava_sure s JOIN dosya d ON d.id = s.dosya_id WHERE s.id = $1", &[&id])
                .map_err(hata)?
                .ok_or("Süre bulunamadı.")?;
            Some((r.get(0), r.get(1)))
        }
        None => None,
    };
    let (dosya, yargi) = match mevcut {
        Some(x) => x,
        None => {
            let d = g["dosya"].as_i64().ok_or("Dosya seçilmeli.")?;
            (d, dava_dosyasi(&mut tx, d)?.0)
        }
    };
    let kural_id = g["kural"].as_i64();
    let (ad, son_gun) = match kural_id {
        Some(kid) => {
            let r = tx
                .query_opt("SELECT ad, miktar, birim, adli_tatil_uzama_gun, yargi_turu FROM sure_kurali WHERE id = $1", &[&kid])
                .map_err(hata)?
                .ok_or("Süre kuralı bulunamadı.")?;
            if r.get::<_, i16>(4) != yargi {
                return Err("Seçilen kural bu dosyanın yargı türüne ait değil.".into());
            }
            let kural = Kural { miktar: i32::from(r.get::<_, i16>(1)), birim: r.get(2), adli_tatil_uzama_gun: r.get::<_, Option<i16>>(3).map(i32::from) };
            let ad = Some(metin(g, "ad")).filter(|a| !a.is_empty()).unwrap_or_else(|| r.get(0));
            (ad, son_gun_db(&mut tx, baslangic, &kural)?)
        }
        None => {
            // Kuralsız (mahkemenin verdiği kesin süre gibi): son gün elle.
            let ad = metin(g, "ad");
            if ad.is_empty() {
                return Err("Kural seçilmeli ya da sürenin adı yazılmalı.".into());
            }
            (ad, elle.ok_or("Kuralsız sürede son gün elle seçilmeli.")?)
        }
    };
    if son_gun < baslangic || elle.is_some_and(|e| e < baslangic) {
        return Err("Son gün başlangıçtan önce olamaz.".into());
    }
    let aciklama = metin(g, "aciklama");
    let id = match g["id"].as_i64() {
        Some(id) => {
            tx.execute(
                "UPDATE dava_sure SET kural_id = $2, ad = $3, baslangic = $4, son_gun = $5, elle_son_gun = $6, durum = $7, aciklama = $8,
                        guncelleme = now() WHERE id = $1",
                &[&id, &kural_id, &ad, &baslangic, &son_gun, &elle, &durum, &aciklama],
            )
            .map_err(hata)?;
            id
        }
        None => tx
            .query_one(
                "INSERT INTO dava_sure (dosya_id, kural_id, ad, baslangic, son_gun, elle_son_gun, durum, aciklama, giren_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
                &[&dosya, &kural_id, &ad, &baslangic, &son_gun, &elle, &durum, &aciklama, &k.id],
            )
            .map_err(hata)?
            .get(0),
    };
    sure_onerisi(&mut tx, id)?;
    tx.commit().map_err(hata)?;
    Ok(id)
}

pub fn sure_sil<C: GenericClient>(c: &mut C, id: i64) -> Result<(), String> {
    if c.execute("DELETE FROM dava_sure WHERE id = $1", &[&id]).map_err(hata)? != 1 {
        return Err("Süre bulunamadı.".into());
    }
    Ok(())
}

/// Son günü geçmiş açık süreleri "geçti" yapar (gün başında; sayısını döner). Bekleyen önerileri de kalkar.
pub fn gecen_sureler<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<u64, String> {
    let mut tx = c.transaction().map_err(hata)?;
    let idler: Vec<i64> = tx
        .query(
            "UPDATE dava_sure SET durum = 'gecti', guncelleme = now() WHERE durum = 'acik' AND coalesce(elle_son_gun, son_gun) < $1 RETURNING id",
            &[&bugun],
        )
        .map_err(hata)?
        .iter()
        .map(|r| r.get(0))
        .collect();
    for id in &idler {
        bekleyenleri_sil(&mut tx, &format!("sure:{id}:"))?;
    }
    tx.commit().map_err(hata)?;
    Ok(idler.len() as u64)
}

// ── Kararlar ────────────────────────────────────────────────────────────────────────────────────

pub fn karar_kaydet<C: GenericClient>(c: &mut C, k: &Kisi, g: &Value) -> Result<i64, String> {
    let tur = Some(metin(g, "tur")).filter(|t| !t.is_empty()).unwrap_or_else(|| "nihai".into());
    let yol = metin(g, "kanun_yolu");
    if !["nihai", "ara", "istinaf", "temyiz"].contains(&tur.as_str()) || !["", "istinaf", "temyiz", "itiraz", "yok"].contains(&yol.as_str()) {
        return Err("Karar türü ya da kanun yolu geçersiz.".into());
    }
    let (kt, tt, kb, ks) = (tarih_al(g, "karar_tarihi")?, tarih_al(g, "teblig_tarihi")?, tarih_al(g, "kanun_yolu_basvuru")?, tarih_al(g, "kesinlesme_tarihi")?);
    let (no, ozet, ust, ust_no) = (metin(g, "karar_no"), metin(g, "ozet"), metin(g, "ust_mahkeme"), metin(g, "ust_esas_no"));
    if let Some(id) = g["id"].as_i64() {
        let n = c
            .execute(
                "UPDATE dava_karar SET tur = $2, karar_tarihi = $3, karar_no = $4, ozet = $5, teblig_tarihi = $6, kanun_yolu = $7,
                        kanun_yolu_basvuru = $8, ust_mahkeme = $9, ust_esas_no = $10, kesinlesme_tarihi = $11, guncelleme = now() WHERE id = $1",
                &[&id, &tur, &kt, &no, &ozet, &tt, &yol, &kb, &ust, &ust_no, &ks],
            )
            .map_err(hata)?;
        return if n == 1 { Ok(id) } else { Err("Karar bulunamadı.".into()) };
    }
    let dosya = g["dosya"].as_i64().ok_or("Dosya seçilmeli.")?;
    dava_dosyasi(c, dosya)?;
    c.query_one(
        "INSERT INTO dava_karar (dosya_id, tur, karar_tarihi, karar_no, ozet, teblig_tarihi, kanun_yolu, kanun_yolu_basvuru, ust_mahkeme,
                                 ust_esas_no, kesinlesme_tarihi, giren_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) RETURNING id",
        &[&dosya, &tur, &kt, &no, &ozet, &tt, &yol, &kb, &ust, &ust_no, &ks, &k.id],
    )
    .map(|r| r.get(0))
    .map_err(hata)
}

pub fn karar_sil<C: GenericClient>(c: &mut C, id: i64) -> Result<(), String> {
    if c.execute("DELETE FROM dava_karar WHERE id = $1", &[&id]).map_err(hata)? != 1 {
        return Err("Karar bulunamadı.".into());
    }
    Ok(())
}

// ── Dosyanın dava bilgisi (pencere ve sayfa için) ───────────────────────────────────────────────

pub fn dosya_dava_bilgisi<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Value, String> {
    let (yargi, sorumlu) = dava_dosyasi(c, dosya)?;
    let durusmalar: Vec<Value> = c
        .query(
            // UYAP duruşma listesindeki karşılığı (dava_durusma): UYAP'ın yazdığı sonuç ve son alımda listede olmaması.
            "SELECT d.id, d.tarih, to_char(d.saat, 'HH24:MI'), d.yer, d.tur, d.durum, d.sonuc, d.ara_karar, d.kaynak,
                    COALESCE(u.islem_sonucu_aciklama, ''), (u.gorunmuyor IS NOT NULL)
               FROM durusma d
               LEFT JOIN LATERAL (SELECT islem_sonucu_aciklama, gorunmuyor FROM uyap_durusma WHERE durusma_id = d.id ORDER BY son_gorulme DESC LIMIT 1) u ON true
              WHERE d.dosya_id = $1
              ORDER BY d.tarih DESC, d.saat DESC NULLS LAST, d.id DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            let (tur, durum): (String, String) = (r.get(4), r.get(5));
            json!({"id": r.get::<_, i64>(0), "tarih": r.get::<_, NaiveDate>(1).to_string(), "saat": r.get::<_, Option<String>>(2),
                   "yer": r.get::<_, String>(3), "tur": tur, "tur_etiket": etiket(DURUSMA_TURLERI, &tur), "durum": durum,
                   "durum_etiket": etiket(DURUSMA_DURUMLARI, &durum), "sonuc": r.get::<_, String>(6), "ara_karar": r.get::<_, String>(7),
                   "kaynak": r.get::<_, String>(8), "uyap_sonuc": r.get::<_, String>(9), "uyap_gorunmuyor": r.get::<_, bool>(10)})
        })
        .collect();
    let sureler: Vec<Value> = c
        .query(
            "SELECT id, kural_id, ad, baslangic, son_gun, elle_son_gun, durum, aciklama, kaynak FROM dava_sure WHERE dosya_id = $1
              ORDER BY (durum = 'acik') DESC, coalesce(elle_son_gun, son_gun), id",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            let durum: String = r.get(6);
            let (son, elle): (NaiveDate, Option<NaiveDate>) = (r.get(4), r.get(5));
            json!({"id": r.get::<_, i64>(0), "kural": r.get::<_, Option<i64>>(1), "ad": r.get::<_, String>(2),
                   "baslangic": r.get::<_, NaiveDate>(3).to_string(), "hesaplanan_son_gun": son.to_string(),
                   "elle_son_gun": elle.map(|e| e.to_string()), "son_gun": elle.unwrap_or(son).to_string(),
                   "durum": durum, "durum_etiket": etiket(SURE_DURUMLARI, &durum), "aciklama": r.get::<_, String>(7), "kaynak": r.get::<_, String>(8)})
        })
        .collect();
    let kararlar: Vec<Value> = c
        .query(
            "SELECT id, tur, karar_tarihi, karar_no, ozet, teblig_tarihi, kanun_yolu, kanun_yolu_basvuru, ust_mahkeme, ust_esas_no,
                    kesinlesme_tarihi, kaynak FROM dava_karar WHERE dosya_id = $1 ORDER BY karar_tarihi DESC NULLS LAST, id DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            let t = |i: usize| r.get::<_, Option<NaiveDate>>(i).map(|d| d.to_string());
            json!({"id": r.get::<_, i64>(0), "tur": r.get::<_, String>(1), "karar_tarihi": t(2), "karar_no": r.get::<_, String>(3),
                   "ozet": r.get::<_, String>(4), "teblig_tarihi": t(5), "kanun_yolu": r.get::<_, String>(6), "kanun_yolu_basvuru": t(7),
                   "ust_mahkeme": r.get::<_, String>(8), "ust_esas_no": r.get::<_, String>(9), "kesinlesme_tarihi": t(10),
                   "kaynak": r.get::<_, String>(11)})
        })
        .collect();
    Ok(json!({"yargi_turu": yargi, "sorumlu_id": sorumlu, "durusmalar": durusmalar, "sureler": sureler, "kararlar": kararlar}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mahkeme_turu_kodu_bulunur() {
        let k = |kayitli: &str, ad: &str| mahkeme_turu_kodu(kayitli, ad);
        assert_eq!(k("0920", "").as_deref(), Some("0920"), "kayıtlı kod önce");
        assert_eq!(k("0992", "İzmir 5. Asliye Hukuk Mahkemesi").as_deref(), Some("0920"), "099x aramada tutmaz: addan");
        assert_eq!(k("", "İZMİR 8. AĞIR CEZA MAHKEMESİ").as_deref(), Some("0901"));
        assert_eq!(k("", "Kemalpaşa 3. Asliye Ceza Mahkemesi").as_deref(), Some("0921"));
        assert_eq!(k("", "İzmir 12. İcra Ceza Mahkemesi").as_deref(), Some("0924"));
        assert_eq!(k("", "İzmir 3. İcra Hukuk Mahkemesi").as_deref(), Some("0925"));
        assert_eq!(k("", "İzmir Bölge Adliye Mahkemesi 11. Ceza Dairesi").as_deref(), Some("7702"));
        assert_eq!(k("", "İzmir 2. İş Mahkemesi").as_deref(), Some("0908"));
        assert_eq!(k("", "İzmir 4. Fikri ve Sınai Haklar Hukuk Mahkemesi").as_deref(), Some("0913"));
        assert_eq!(k("", "İzmir 1. Sulh Ceza Hakimliği"), None, "bilinmeyen tür aranmaz");
    }

    fn g(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn kural(miktar: i32, birim: &str, uzama: Option<i32>) -> Kural {
        Kural { miktar, birim: birim.into(), adli_tatil_uzama_gun: uzama }
    }

    #[test]
    fn sure_hesabi() {
        let bos = Tatiller::new();
        let adli = |y: i32| varsayilan_adli_tatil(y);
        // 2 hafta: Salı 1.12.2026 → Salı 15.12.2026.
        assert_eq!(son_gun_hesapla(g(2026, 12, 1), &kural(2, "hafta", Some(7)), &adli, &bos), Some(g(2026, 12, 15)));
        // Hafta sonuna düşen son gün → Pazartesi. 5.12.2026 Cumartesi + 7 gün = 12.12 Cumartesi → 14.12.
        assert_eq!(son_gun_hesapla(g(2026, 12, 5), &kural(7, "gun", None), &adli, &bos), Some(g(2026, 12, 14)));
        // Resmî tatil kaydırması.
        let tatil: Tatiller = [g(2026, 12, 15)].into_iter().collect();
        assert_eq!(son_gun_hesapla(g(2026, 12, 1), &kural(2, "hafta", None), &adli, &tatil), Some(g(2026, 12, 16)));
        // Adli tatile denk gelen: 10.7.2026 + 2 hafta = 24.7 (tatilde) → 31.8 + 7 = 7.9.2026 Pazartesi.
        assert_eq!(son_gun_hesapla(g(2026, 7, 10), &kural(2, "hafta", Some(7)), &adli, &bos), Some(g(2026, 9, 7)));
        // Ceza (3 gün uzama): 3.9.2026 Perşembe.
        assert_eq!(son_gun_hesapla(g(2026, 7, 10), &kural(2, "hafta", Some(3)), &adli, &bos), Some(g(2026, 9, 3)));
        // Adli tatilden etkilenmeyen kural.
        assert_eq!(son_gun_hesapla(g(2026, 7, 10), &kural(2, "hafta", None), &adli, &bos), Some(g(2026, 7, 24)));
        // Tatil sınırı: 31.8 tatil içinde, 1.9 dışında.
        assert_eq!(son_gun_hesapla(g(2026, 8, 17), &kural(2, "hafta", Some(7)), &adli, &bos), Some(g(2026, 9, 7)));
        assert_eq!(son_gun_hesapla(g(2026, 8, 18), &kural(2, "hafta", Some(7)), &adli, &bos), Some(g(2026, 9, 1)));
        // Ay: 31 Ocak + 1 ay = 28 Şubat 2027 (Pazar) → 1 Mart; artık yıl 2028: 29 Şubat Salı.
        assert_eq!(son_gun_hesapla(g(2027, 1, 31), &kural(1, "ay", None), &adli, &bos), Some(g(2027, 3, 1)));
        assert_eq!(son_gun_hesapla(g(2028, 1, 31), &kural(1, "ay", None), &adli, &bos), Some(g(2028, 2, 29)));
        // 30 gün (idari).
        assert_eq!(son_gun_hesapla(g(2026, 11, 2), &kural(30, "gun", Some(7)), &adli, &bos), Some(g(2026, 12, 2)));
        assert_eq!(ham_son_gun(g(2026, 1, 1), 1, "yil"), None);
    }

    #[test]
    fn is_gunu_geriye() {
        let tatil: Tatiller = [g(2026, 12, 11)].into_iter().collect();
        // 14.12 Pazartesi'den 2 iş günü önce: 11.12 Cuma tatil → 10.12 Perşembe, 9.12 Çarşamba.
        assert_eq!(is_gunu_once(g(2026, 12, 14), 2, &tatil), g(2026, 12, 9));
        assert_eq!(onceki_is_gunu(g(2026, 12, 13), &Tatiller::new()), g(2026, 12, 11));
    }
}

/// Uçtan uca (gerçek PostgreSQL; `veritabani::tests::uctan_uca` çağırır).
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    let bugun = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    c.batch_execute(
        "INSERT INTO kullanici (hesap_adi, ad, rol) VALUES ('dava-av@buro', 'Avukat Bir', 'uye'), ('dava-iki@buro', 'Avukat İki', 'uye'),
                ('dava-yon@buro', 'Yönetici', 'yonetici') ON CONFLICT DO NOTHING",
    )
    .unwrap();
    let kisi = |c: &mut postgres::Client, h: &str| is_veri::kisi_bul(c, h).unwrap().unwrap();
    let (av, iki, yon) = (kisi(c, "dava-av@buro"), kisi(c, "dava-iki@buro"), kisi(c, "dava-yon@buro"));
    // Hukuk dosyası (yargı türü 1) ve bir icra dosyası.
    let kunye = json!({"dosyaId": "dv-2026/301", "dosyaNo": "2026/301", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 15,
                       "dosyaTur": "Hukuk Dava Dosyası", "birimAdi": "Dava Denemesi 3. Asliye Hukuk Mahkemesi", "birimId": 98761});
    let (dosya, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &kunye, Some(crate::icra_veri::YargiTuru::Hukuk.kod())).unwrap();
    let kunye2 = json!({"dosyaId": "dv-2026/302", "dosyaNo": "2026/302", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
                        "dosyaTur": "İcra Dosyası", "birimAdi": "Dava Denemesi İcra Dairesi", "birimId": 98762});
    let (icra, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &kunye2, Some(crate::icra_veri::YargiTuru::Icra.kod())).unwrap();
    sorumlu_ata(c, dosya, Some(av.id)).unwrap();

    // Hazır kurallar doğrulanmamış gelir.
    let ks = kurallar(c).unwrap();
    let istinaf = ks.as_array().unwrap().iter().find(|x| x["yargi_turu"] == 1 && x["tur"] == "istinaf").unwrap().clone();
    assert_eq!((&istinaf["miktar"], &istinaf["birim"], &istinaf["dogrulandi"]), (&json!(2), &json!("hafta"), &json!(false)));
    assert!(ks.as_array().unwrap().iter().any(|x| x["yargi_turu"] == 6 && x["tur"] == "istinaf" && x["miktar"] == 30));

    // Duruşma (iki kişiden biri girer; öneriler dosyanın sorumlusuna düşer).
    assert!(durusma_kaydet(c, &iki, &json!({"dosya": icra, "tarih": "2026-12-20"})).unwrap_err().contains("dava dosyası değil"));
    let d1 = durusma_kaydet(c, &iki, &json!({"dosya": dosya, "tarih": "2026-12-17", "saat": "10:30", "yer": "Duruşma salonu 4", "tur": "on_inceleme"})).unwrap();
    let on = oneriler(c, &av, false).unwrap();
    let on = on.as_array().unwrap();
    assert_eq!(on.len(), 3, "{on:?}");
    // 17.12.2026 Perşembe: hazırlık 14.12 Pazartesi, duruşma günü saatli, sonuç 18.12 Cuma.
    assert_eq!((&on[0]["son_tarih"], &on[0]["baslik"]), (&json!("2026-12-14"), &json!("Ön inceleme hazırlığı (17.12.2026 10:30)")));
    assert_eq!((&on[1]["son_tarih"], &on[1]["son_saat"], &on[1]["tur"]), (&json!("2026-12-17"), &json!("10:30"), &json!("durusma")));
    assert_eq!(on[2]["son_tarih"], "2026-12-18");
    assert!(oneriler(c, &iki, false).unwrap().as_array().unwrap().is_empty(), "başkasının önerisi görünmez");
    assert_eq!(oneriler(c, &yon, true).unwrap().as_array().unwrap().len(), 3, "yönetici hepsini görür");
    let say = |c: &mut postgres::Client| -> i64 { c.query_one("SELECT count(*) FROM gorev WHERE dosya_id = $1", &[&dosya]).unwrap().get(0) };
    assert_eq!(say(c), 0, "öneri iş değildir");

    // Onay: başkası onaylayamaz; sahibi onaylar (saat düzeltilerek); reddedilen geri gelmez.
    let (hazirlik, gun, sonuc) = (on[0]["id"].as_i64().unwrap(), on[1]["id"].as_i64().unwrap(), on[2]["id"].as_i64().unwrap());
    assert!(oneri_onayla(c, &iki, gun, &json!({}), bugun).unwrap_err().contains("başka bir kişiye"));
    let gorev = oneri_onayla(c, &av, gun, &json!({"son_saat": "11:00"}), bugun).unwrap();
    let r = c.query_one("SELECT tur, son_tarih, to_char(son_saat, 'HH24:MI'), sorumlu_id, durum, yer, konu FROM gorev WHERE id = $1", &[&gorev]).unwrap();
    assert_eq!(
        (r.get::<_, String>(0), r.get::<_, NaiveDate>(1), r.get::<_, String>(2), r.get::<_, Option<i64>>(3), r.get::<_, String>(4), r.get::<_, String>(5), r.get::<_, String>(6)),
        ("durusma".into(), NaiveDate::from_ymd_opt(2026, 12, 17).unwrap(), "11:00".into(), Some(av.id), "acik".into(), "Duruşma salonu 4".into(), "dava".into())
    );
    assert!(oneri_onayla(c, &av, gun, &json!({}), bugun).unwrap_err().contains("zaten karar"));
    oneri_reddet(c, &av, hazirlik).unwrap();

    // Duruşma ertelenip yeni tarih girilince: bekleyen öneri ve açık iş kayar, reddedilen geri gelmez.
    durusma_kaydet(c, &av, &json!({"id": d1, "tarih": "2027-01-12", "saat": "09:00", "yer": "Duruşma salonu 4", "tur": "on_inceleme"})).unwrap();
    let r = c.query_one("SELECT son_tarih, to_char(son_saat, 'HH24:MI') FROM gorev WHERE id = $1", &[&gorev]).unwrap();
    assert_eq!((r.get::<_, NaiveDate>(0), r.get::<_, String>(1)), (NaiveDate::from_ymd_opt(2027, 1, 12).unwrap(), "09:00".into()));
    let on = oneriler(c, &av, false).unwrap();
    assert_eq!(on.as_array().unwrap().len(), 1, "yalnız sonuç önerisi bekliyor: {on}");
    assert_eq!((&on[0]["id"], &on[0]["son_tarih"]), (&json!(sonuc), &json!("2027-01-13")));
    let red: String = c.query_one("SELECT durum FROM is_oneri WHERE id = $1", &[&hazirlik]).unwrap().get(0);
    assert_eq!(red, "reddedildi");
    // Duruşma yapıldı: bekleyen öneri kalkar.
    durusma_kaydet(c, &av, &json!({"id": d1, "tarih": "2027-01-12", "tur": "on_inceleme", "durum": "yapildi", "sonuc": "Tahkikata geçildi."})).unwrap();
    assert!(oneriler(c, &av, false).unwrap().as_array().unwrap().is_empty());

    // Süre: kuraldan (istinaf, adli tatile denk gelen) ve kuralsız kesin süre.
    let kid = istinaf["id"].as_i64().unwrap();
    let s1 = sure_kaydet(c, &av, &json!({"dosya": dosya, "kural": kid, "baslangic": "2026-07-10"})).unwrap();
    let son: NaiveDate = c.query_one("SELECT son_gun FROM dava_sure WHERE id = $1", &[&s1]).unwrap().get(0);
    assert_eq!(Some(son), NaiveDate::from_ymd_opt(2026, 9, 7), "adli tatil uzaması");
    let idari_kural = ks.as_array().unwrap().iter().find(|x| x["yargi_turu"] == 6).unwrap()["id"].as_i64().unwrap();
    assert!(sure_kaydet(c, &av, &json!({"dosya": dosya, "kural": idari_kural, "baslangic": "2026-12-01"})).unwrap_err().contains("yargı türüne ait değil"));
    assert!(sure_kaydet(c, &av, &json!({"dosya": dosya, "ad": "Kesin süre"})).unwrap_err().contains("başlangıç"));
    assert!(sure_kaydet(c, &av, &json!({"dosya": dosya, "ad": "Kesin süre", "baslangic": "2026-12-01"})).unwrap_err().contains("elle"));
    let s2 = sure_kaydet(c, &av, &json!({"dosya": dosya, "ad": "Delil listesi (kesin süre)", "baslangic": "2026-12-01", "elle_son_gun": "2026-12-15"})).unwrap();
    let on = oneriler(c, &av, false).unwrap();
    let so = on.as_array().unwrap().iter().find(|x| x["sure"] == json!(s2)).expect("süre önerisi");
    // 15.12.2026 Salı'dan 2 iş günü önce: 11.12 Cuma.
    assert_eq!((&so["son_tarih"], &so["baslik"]), (&json!("2026-12-11"), &json!("Delil listesi (kesin süre) — son gün 15.12.2026")));
    // Geçen süreler: s1'in son günü (7.9.2026) 1.12.2026'dan önce → geçti, önerisi kalkar.
    assert_eq!(gecen_sureler(c, bugun).unwrap(), 1);
    assert!(!oneriler(c, &av, false).unwrap().as_array().unwrap().iter().any(|x| x["sure"] == json!(s1)));
    // Elle düzeltilen son gün öneriyi kaydırır.
    sure_kaydet(c, &av, &json!({"id": s2, "ad": "Delil listesi (kesin süre)", "baslangic": "2026-12-01", "elle_son_gun": "2026-12-22"})).unwrap();
    let on = oneriler(c, &av, false).unwrap();
    assert_eq!(on.as_array().unwrap().iter().find(|x| x["sure"] == json!(s2)).unwrap()["son_tarih"], "2026-12-18");

    // Karar ve dosya bilgisi.
    karar_kaydet(c, &av, &json!({"dosya": dosya, "karar_tarihi": "2027-02-01", "karar_no": "2027/12", "ozet": "Davanın kabulüne.", "kanun_yolu": "istinaf"})).unwrap();
    assert!(karar_kaydet(c, &av, &json!({"dosya": dosya, "kanun_yolu": "yargitay"})).is_err());
    let b = dosya_dava_bilgisi(c, dosya).unwrap();
    assert_eq!((b["yargi_turu"].as_i64(), b["sorumlu_id"].as_i64()), (Some(1), Some(av.id)));
    assert_eq!(b["durusmalar"][0]["durum_etiket"], "Yapıldı");
    assert_eq!(b["sureler"][0]["son_gun"], "2026-12-22", "açık süre önde: {}", b["sureler"]);
    assert_eq!(b["kararlar"][0]["karar_no"], "2027/12");
    assert!(dosya_dava_bilgisi(c, icra).is_err());

    // Kural düzenleme doğrulanmış sayılır; adli tatil yıl satırı hesabı değiştirir.
    kural_kaydet(c, &json!({"id": kid, "ad": "İstinaf", "miktar": 2, "birim": "hafta", "adli_tatil_uzama_gun": 7})).unwrap();
    assert_eq!(kurallar(c).unwrap().as_array().unwrap().iter().find(|x| x["id"] == json!(kid)).unwrap()["dogrulandi"], true);
    adli_tatil_kaydet(c, 2026, NaiveDate::from_ymd_opt(2026, 7, 20).unwrap(), NaiveDate::from_ymd_opt(2026, 7, 31).unwrap()).unwrap();
    let s3 = sure_kaydet(c, &av, &json!({"dosya": dosya, "kural": kid, "baslangic": "2026-08-10"})).unwrap();
    let son: NaiveDate = c.query_one("SELECT son_gun FROM dava_sure WHERE id = $1", &[&s3]).unwrap().get(0);
    assert_eq!(Some(son), NaiveDate::from_ymd_opt(2026, 8, 24), "kısaltılmış adli tatil dışında");
    assert!(adli_tatil_kaydet(c, 2026, NaiveDate::from_ymd_opt(2027, 7, 20).unwrap(), NaiveDate::from_ymd_opt(2027, 8, 31).unwrap()).is_err());
}
