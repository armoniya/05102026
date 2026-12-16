//! Duruşma listesi UYAP'tan (15.12.2026). Plan: docs/claude-notlar/planlar/dava-dosya-penceresi.md, Aşama 1.
//!
//! Kaynak UYAP İşlemlerim › Duruşma Sorgula ve Takip ekranının isteği: `avukat_durusma_sorgula_brd.ajx
//! {baslangicTarihi, bitisTarihi}` (gg.aa.yyyy; aralık en çok 30 gün, PRTL_GNL_1-1). Avukatın bütün dosyalarının
//! duruşmalarını düz dizi olarak verir (`kayitId` kalıcı, `dosyaId` oturuma özgü).
//!
//! Kullanıcı kararları (15.12.2026): kendiliğinden arka plan işi YOK; UYAP oturumu açılınca sayfa sorar, öğleden önce
//! bir kez ve öğleden sonra bir kez; o yarım günde liste alınmışsa sorulmaz. Önümüzdeki 60 gün = 2 istek (çok
//! avukatlı büroda avukat başına 2). Eşleme UYAP birim kimliği + dosya numarası; taraf adlarıyla eşleme yapılmaz.
//!
//! Eşleşen duruşma `durusma` tablosuna (kaynak `uyap`) yazılır; hazırlık / duruşma / sonuç önerileri ve tarih
//! kayması `dava_veri::durusma_onerileri` ile. Listede artık görünmeyen duruşma silinmez, işaretlenir. Büroda dosyası
//! olmayan duruşma `uyap_durusma`da kalır ve Dava sayfasında ayrı grupta görünür.
//!
//!   GET  /__uyap_agent__/dava_durusma            → {tarama|null, durum: {son_alim, bu_yarim_alindi, yarim}}
//!   POST /__uyap_agent__/dava_durusma            → {tarama}   (2 istek; sürmekte olan varsa o döner)
//!   POST /__uyap_agent__/dava_durusma/<id>/iptal → {tarama}
//!   POST /__uyap_agent__/dava_durusma/<id>/captcha {token|null} → {tarama}

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use chrono::{Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use once_cell::sync::Lazy;
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::evrak_toplu::{self, Indirme, BITTI, CALISIYOR, CAPTCHA, HATA, IPTAL, KAPSAM_TUM, SIRADA};

pub const ON_EK: &str = "/__uyap_agent__/dava_durusma";
const UC: &str = "avukat_durusma_sorgula_brd.ajx";
/// Önümüzdeki gün sayısı (kullanıcı kararı) ve UYAP'ın aralık sınırı.
pub const GUN: i64 = 60;
const DILIM_GUN: i64 = 30;
const ISTEK_ARASI_SN: f64 = 3.5;
const YAVAS_EN_COK_SN: f64 = 7.0;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

// ── Saf hesaplar ────────────────────────────────────────────────────────────────────────────────

/// Alınacak aralıklar: bugünden başlayıp `GUN` gün, her biri en çok 30 gün (UYAP sınırı).
pub fn araliklar(bugun: NaiveDate) -> Vec<(NaiveDate, NaiveDate)> {
    let mut l = Vec::new();
    let mut bas = bugun;
    let son = bugun + Duration::days(GUN - 1);
    while bas <= son {
        let bit = (bas + Duration::days(DILIM_GUN - 1)).min(son);
        l.push((bas, bit));
        bas = bit + Duration::days(1);
    }
    l
}

/// Şu anın yarım gününün başlangıcı (00:00 ya da 12:00) ve öğleden sonra mı.
pub fn yarim_gun(simdi: NaiveDateTime) -> (NaiveDateTime, bool) {
    let ogleden_sonra = simdi.hour() >= 12;
    let saat = if ogleden_sonra { NaiveTime::from_hms_opt(12, 0, 0) } else { NaiveTime::from_hms_opt(0, 0, 0) };
    (simdi.date().and_time(saat.expect("saat")), ogleden_sonra)
}

/// Dosya numarasındaki bütün yıl / sıra çiftleri. Yenilenen dosya "2026/5683 - ( 2022/11833 )" iki numara taşır.
pub fn numaralar(dosya_no: &str) -> Vec<(i32, i32)> {
    static RE: Lazy<regex::Regex> = Lazy::new(|| regex::Regex::new(r"(\d{4})\s*/\s*(\d{1,9})").expect("desen"));
    RE.captures_iter(dosya_no).filter_map(|m| Some((m[1].parse().ok()?, m[2].parse().ok()?))).collect()
}

/// UYAP'ın işlem türü → bizim duruşma türümüz.
pub fn tur_kodu(islem_turu_aciklama: &str) -> &'static str {
    let k = crate::icra_tebligat::tr_kucuk(islem_turu_aciklama);
    if k.contains("kesif") {
        "kesif"
    } else if k.contains("on inceleme") {
        "on_inceleme"
    } else if k.contains("bilirkisi") {
        "bilirkisi"
    } else if k.contains("tahkikat") {
        "tahkikat"
    } else if k.contains("karar") {
        "karar"
    } else {
        "durusma"
    }
}

/// UYAP'ın işlem sonucu → bizim durumumuz. Yalnız açıkça iptal / düşme bildiren sonuç durumu değiştirir; "Günü Verildi",
/// "Duruşma Devam Ediyor" ve bilinmeyen sonuçlar beklemede kalır (kullanıcı sonucu kendisi yazar).
pub fn durum_kodu(islem_sonucu_aciklama: &str) -> &'static str {
    let k = crate::icra_tebligat::tr_kucuk(islem_sonucu_aciklama);
    if k.contains("iptal") {
        "iptal"
    } else if k.contains("dus") {
        "dustu"
    } else {
        "bekliyor"
    }
}

fn metin(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn kirp(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// UYAP yanıtının tek duruşması, kaydedilecek biçimde.
#[derive(Debug, Clone, PartialEq)]
pub struct Satir {
    pub kayit_id: i64,
    pub birim_id: String,
    pub mahkeme: String,
    pub dosya_no: String,
    pub dosya_tur_kod: i32,
    pub dosya_tur: String,
    pub birim_turu2: String,
    pub birim_turu3: String,
    pub tarih_saat: NaiveDateTime,
    pub islem_turu: i32,
    pub islem_turu_aciklama: String,
    pub islem_sonucu: i32,
    pub islem_sonucu_aciklama: String,
    pub taraflar: Value,
    pub edurusma: Value,
    pub uyap_dosya_id: String,
}

/// Yanıtın öğeleri; kimliği, birimi, numarası ya da tarihi okunamayan öğe atlanır (sayısı döner).
pub fn ayikla(veri: &Value) -> (Vec<Satir>, usize) {
    let Some(l) = veri.as_array() else { return (Vec::new(), 0) };
    let mut out = Vec::new();
    let mut atlanan = 0;
    for x in l {
        let kayit = x.get("kayitId").and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())));
        let tarih = x.get("tarihSaat").and_then(crate::icra_veri::tarih::coz);
        let (birim, no) = (metin(x, "birimId"), metin(x, "dosyaNo"));
        let (Some(kayit_id), Some(tarih_saat)) = (kayit, tarih) else {
            atlanan += 1;
            continue;
        };
        if birim.is_empty() || numaralar(&no).is_empty() {
            atlanan += 1;
            continue;
        }
        let tam = |k: &str| x.get(k).and_then(Value::as_i64).unwrap_or(0) as i32;
        let taraflar: Vec<Value> = x
            .get("dosyaTaraflari")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|t| json!({"isim": kirp(&metin(t, "isim"), 255), "sifat": kirp(&metin(t, "sifat"), 120), "vekil": t.get("isVekil").and_then(Value::as_bool).unwrap_or(false)}))
                    .collect()
            })
            .unwrap_or_default();
        let b = |k: &str| x.get(k).and_then(Value::as_bool).unwrap_or(false);
        out.push(Satir {
            kayit_id,
            birim_id: kirp(&birim, 32),
            mahkeme: kirp(&metin(x, "yerelBirimAd"), 255),
            dosya_no: kirp(&no, 255),
            dosya_tur_kod: tam("dosyaTurKod"),
            dosya_tur: kirp(&metin(x, "dosyaTurKodAciklama"), 255),
            birim_turu2: kirp(&metin(x, "birimTuru2"), 8),
            birim_turu3: kirp(&metin(x, "birimTuru3"), 8),
            tarih_saat,
            islem_turu: tam("islemTuru"),
            islem_turu_aciklama: kirp(&metin(x, "islemTuruAciklama"), 255),
            islem_sonucu: tam("islemSonucu"),
            islem_sonucu_aciklama: kirp(&metin(x, "islemSonucuAciklama"), 255),
            taraflar: Value::Array(taraflar),
            edurusma: json!({"katil": b("katilButonAktifMi"), "talep_durumu": kirp(&metin(x, "talepDurumu"), 60),
                             "birim_talep": b("isEDurusmaBirimTalepValid"), "saat_talep": b("isEDurusmaSaatTalepValid"),
                             "guncellenecek": b("isEDurusmaGuncellenecek")}),
            uyap_dosya_id: kirp(&metin(x, "dosyaId"), 255),
        });
    }
    (out, atlanan)
}

// ── Veritabanı ──────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ozet {
    pub adet: usize,
    pub eslesen: usize,
    pub yeni: usize,
    pub degisen: usize,
    pub gorunmeyen: usize,
}

/// Duruşmanın büro dosyası: UYAP birim kimliği + dosya numarası. Numaralar iki yönde eşleşir: duruşmadaki her yıl /
/// sıra büro kaydının yıl / sırasıyla ya da büro kaydının numara metnindeki herhangi bir numarayla (yenilenen dosyada
/// büro "2026/5683 - ( 2022/11833 )" tutar, UYAP duruşmada eskisini verebilir). Aynı numarada birden çok tür varsa
/// duruşmanın dosya türü, sonra açık dosya önce.
fn dosya_bul<C: GenericClient>(c: &mut C, s: &Satir) -> Result<Option<(i64, i16)>, String> {
    let n = numaralar(&s.dosya_no);
    let yillar: Vec<i32> = n.iter().map(|x| x.0).collect();
    let siralar: Vec<i32> = n.iter().map(|x| x.1).collect();
    let adaylar: Vec<(i64, i16, i32, i32, String, i32, i32)> = c
        .query(
            "SELECT d.id, d.yargi_turu, d.yil, d.sira_no, d.dosya_no, d.tur_kod, d.durum_kod
               FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE b.birim_id = $1",
            &[&s.birim_id],
        )
        .map_err(hata)?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5), r.get(6)))
        .collect();
    let tutar = |a: &(i64, i16, i32, i32, String, i32, i32)| {
        let mut buro = numaralar(&a.4);
        buro.push((a.2, a.3));
        yillar.iter().zip(&siralar).any(|(y, s)| buro.contains(&(*y, *s)))
    };
    Ok(adaylar
        .iter()
        .filter(|a| tutar(a))
        .min_by_key(|a| (a.5 != s.dosya_tur_kod, a.6 != 0, a.0))
        .map(|a| (a.0, a.1)))
}

/// Bir aralığın yanıtını yazar. `alim` = alımın başladığı an (görünmeyen işareti bundan önce görülmüşlere konur).
pub fn kaydet<C: GenericClient>(
    c: &mut C,
    avukat: &str,
    aralik: (NaiveDate, NaiveDate),
    satirlar: &[Satir],
    alim: chrono::DateTime<Local>,
) -> Result<Ozet, String> {
    let mut tx = c.transaction().map_err(hata)?;
    let mut o = Ozet { adet: satirlar.len(), ..Default::default() };
    for s in satirlar {
        let dosya = dosya_bul(&mut tx, s)?;
        // Doğru mahkeme türü kodu (kart açarken arama bununla tutar; turu3 tutmuyordu).
        if !s.birim_turu2.is_empty() {
            tx.execute("UPDATE birim SET turu2 = $2, guncelleme = now() WHERE birim_id = $1 AND turu2 <> $2", &[&s.birim_id, &s.birim_turu2])
                .map_err(hata)?;
        }
        let dava = dosya.filter(|(_, y)| crate::dava_veri::DAVA_YARGI_TURLERI.iter().any(|(k, _)| k == y)).map(|(id, _)| id);
        let durusma = match dava {
            Some(d) => {
                o.eslesen += 1;
                Some(durusma_yaz(&mut tx, d, s, &mut o)?)
            }
            None => None,
        };
        tx.execute(
            "INSERT INTO uyap_durusma (kayit_id, avukat, birim_id, mahkeme, dosya_no, dosya_tur_kod, dosya_tur, birim_turu2, birim_turu3,
                                       tarih_saat, islem_turu, islem_turu_aciklama, islem_sonucu, islem_sonucu_aciklama, taraflar,
                                       edurusma, uyap_dosya_id, dosya_id, durusma_id, son_gorulme, gorunmuyor)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, NULL)
             ON CONFLICT (kayit_id) DO UPDATE SET avukat = EXCLUDED.avukat, birim_id = EXCLUDED.birim_id, mahkeme = EXCLUDED.mahkeme,
                 dosya_no = EXCLUDED.dosya_no, dosya_tur_kod = EXCLUDED.dosya_tur_kod, dosya_tur = EXCLUDED.dosya_tur,
                 birim_turu2 = EXCLUDED.birim_turu2, birim_turu3 = EXCLUDED.birim_turu3, tarih_saat = EXCLUDED.tarih_saat,
                 islem_turu = EXCLUDED.islem_turu, islem_turu_aciklama = EXCLUDED.islem_turu_aciklama, islem_sonucu = EXCLUDED.islem_sonucu,
                 islem_sonucu_aciklama = EXCLUDED.islem_sonucu_aciklama, taraflar = EXCLUDED.taraflar, edurusma = EXCLUDED.edurusma,
                 uyap_dosya_id = EXCLUDED.uyap_dosya_id, dosya_id = EXCLUDED.dosya_id,
                 durusma_id = COALESCE(EXCLUDED.durusma_id, uyap_durusma.durusma_id), son_gorulme = EXCLUDED.son_gorulme, gorunmuyor = NULL",
            &[
                &s.kayit_id, &avukat, &s.birim_id, &s.mahkeme, &s.dosya_no, &s.dosya_tur_kod, &s.dosya_tur, &s.birim_turu2, &s.birim_turu3,
                &s.tarih_saat, &s.islem_turu, &s.islem_turu_aciklama, &s.islem_sonucu, &s.islem_sonucu_aciklama, &s.taraflar,
                &s.edurusma, &s.uyap_dosya_id, &dosya.map(|x| x.0), &durusma, &alim,
            ],
        )
        .map_err(hata)?;
    }
    // Bu aralıkta olması gerekirken bu alımda görülmeyenler (aynı avukat): silinmez, işaretlenir.
    let bas = aralik.0.and_hms_opt(0, 0, 0).expect("saat");
    let bit = aralik.1.and_hms_opt(23, 59, 59).expect("saat");
    let gorunmeyen = tx
        .query(
            "UPDATE uyap_durusma SET gorunmuyor = now() WHERE avukat = $1 AND tarih_saat BETWEEN $2 AND $3 AND son_gorulme < $4
               AND gorunmuyor IS NULL RETURNING durusma_id",
            &[&avukat, &bas, &bit, &alim],
        )
        .map_err(hata)?;
    o.gorunmeyen = gorunmeyen.len();
    let idler: Vec<i64> = gorunmeyen.iter().filter_map(|r| r.get::<_, Option<i64>>(0)).collect();
    tx.execute("UPDATE durusma SET uyap_gorunmuyor = now() WHERE id = ANY($1) AND uyap_gorunmuyor IS NULL", &[&idler]).map_err(hata)?;
    tx.commit().map_err(hata)?;
    Ok(o)
}

/// Eşleşen duruşmayı bizim tablomuza yazar: UYAP kimliğiyle kayıtlıysa günceller (kullanıcının değiştirdiği durum
/// korunur; tarih yalnız beklemedeyken kayar), aynı gün elle girilmiş UYAP kimliksiz kayıt varsa ona bağlanır, yoksa
/// yeni kayıt. Öneriler `durusma_onerileri` ile.
fn durusma_yaz<C: GenericClient>(c: &mut C, dosya: i64, s: &Satir, o: &mut Ozet) -> Result<i64, String> {
    let tarih = s.tarih_saat.date();
    let saat = Some(s.tarih_saat.time()).filter(|t| *t != NaiveTime::MIN);
    let tur = tur_kodu(&s.islem_turu_aciklama);
    let durum = durum_kodu(&s.islem_sonucu_aciklama);
    let mevcut = c
        .query_opt("SELECT id, tarih, saat, durum FROM durusma WHERE uyap_kayit_id = $1", &[&s.kayit_id])
        .map_err(hata)?
        .map(|r| (r.get::<_, i64>(0), r.get::<_, NaiveDate>(1), r.get::<_, Option<NaiveTime>>(2), r.get::<_, String>(3)));
    let id = match mevcut {
        Some((id, t0, s0, d0)) => {
            let bekliyor = d0 == "bekliyor";
            let yeni_durum = if bekliyor { durum } else { d0.as_str() };
            if bekliyor && (t0 != tarih || s0 != saat) || yeni_durum != d0 {
                o.degisen += 1;
            }
            c.execute(
                "UPDATE durusma SET tarih = CASE WHEN durum = 'bekliyor' THEN $2 ELSE tarih END,
                                    saat = CASE WHEN durum = 'bekliyor' THEN $3 ELSE saat END,
                                    durum = $4, uyap_sonuc = $5, uyap_gorunmuyor = NULL, guncelleme = now()
                  WHERE id = $1",
                &[&id, &tarih, &saat, &yeni_durum, &s.islem_sonucu_aciklama],
            )
            .map_err(hata)?;
            id
        }
        None => {
            let elle = c
                .query_opt(
                    "SELECT id FROM durusma WHERE dosya_id = $1 AND tarih = $2 AND uyap_kayit_id IS NULL ORDER BY (saat = $3) DESC NULLS LAST, id LIMIT 1",
                    &[&dosya, &tarih, &saat],
                )
                .map_err(hata)?
                .map(|r| r.get::<_, i64>(0));
            match elle {
                Some(id) => {
                    c.execute(
                        "UPDATE durusma SET uyap_kayit_id = $2, saat = COALESCE(saat, $3), uyap_sonuc = $4, guncelleme = now() WHERE id = $1",
                        &[&id, &s.kayit_id, &saat, &s.islem_sonucu_aciklama],
                    )
                    .map_err(hata)?;
                    id
                }
                None => {
                    o.yeni += 1;
                    c.query_one(
                        "INSERT INTO durusma (dosya_id, tarih, saat, tur, durum, kaynak, uyap_kayit_id, uyap_sonuc)
                         VALUES ($1, $2, $3, $4, $5, 'uyap', $6, $7) RETURNING id",
                        &[&dosya, &tarih, &saat, &tur, &durum, &s.kayit_id, &s.islem_sonucu_aciklama],
                    )
                    .map_err(hata)?
                    .get(0)
                }
            }
        }
    };
    crate::dava_veri::durusma_onerileri(c, id)?;
    Ok(id)
}

pub fn alim_yaz<C: GenericClient>(c: &mut C, aralik: (NaiveDate, NaiveDate), o: &Ozet, istek: usize) -> Result<(), String> {
    let n = |x: usize| x as i32;
    c.execute(
        "INSERT INTO uyap_durusma_alim (baslangic, bitis, adet, eslesen, yeni, degisen, gorunmeyen, istek) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        &[&aralik.0, &aralik.1, &n(o.adet), &n(o.eslesen), &n(o.yeni), &n(o.degisen), &n(o.gorunmeyen), &n(istek)],
    )
    .map_err(hata)?;
    Ok(())
}

/// Sayfanın sorusu için: son alım ve bu yarım günde alınıp alınmadığı.
pub fn durum<C: GenericClient>(c: &mut C, simdi: chrono::DateTime<Local>) -> Result<Value, String> {
    let (bas, ogleden_sonra) = yarim_gun(simdi.naive_local());
    let son = c
        .query_opt("SELECT zaman, to_char(zaman, 'DD.MM.YYYY HH24:MI') FROM uyap_durusma_alim ORDER BY zaman DESC LIMIT 1", &[])
        .map_err(hata)?;
    let son_zaman = son.as_ref().map(|r| r.get::<_, chrono::DateTime<Local>>(0));
    let alindi = son_zaman.is_some_and(|z| z.naive_local() >= bas);
    Ok(json!({
        "son_alim": son.map(|r| r.get::<_, String>(1)), "bu_yarim_alindi": alindi,
        "yarim": if ogleden_sonra { "ogleden_sonra" } else { "ogleden_once" }, "gun": GUN,
    }))
}

/// Dava sayfası: büroda dosyası olmayan (ya da dava dosyası olmayan) gelecek duruşmalar.
pub fn buroda_olmayanlar<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<Value, String> {
    let bas = bugun.and_hms_opt(0, 0, 0).expect("saat");
    let l: Vec<Value> = c
        .query(
            "SELECT u.kayit_id, to_char(u.tarih_saat, 'YYYY-MM-DD'), to_char(u.tarih_saat, 'HH24:MI'), u.mahkeme, u.dosya_no, u.dosya_tur,
                    u.islem_turu_aciklama, u.islem_sonucu_aciklama, u.taraflar, u.gorunmuyor IS NOT NULL,
                    u.birim_id, u.uyap_dosya_id, u.dosya_tur_kod, u.birim_turu3, u.birim_turu2, b.yargi_turu, d.id
               FROM uyap_durusma u LEFT JOIN dosya d ON d.id = u.dosya_id LEFT JOIN birim b ON b.birim_id = u.birim_id
              WHERE u.tarih_saat >= $1 AND u.durusma_id IS NULL ORDER BY u.tarih_saat",
            &[&bas],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            let (mahkeme, no): (String, String) = (r.get(3), r.get(4));
            json!({"kayit_id": r.get::<_, i64>(0), "tarih": r.get::<_, String>(1), "saat": r.get::<_, String>(2), "mahkeme": mahkeme.clone(),
                   "dosya_no": no.clone(), "dosya_tur": r.get::<_, String>(5), "tur": r.get::<_, String>(6), "sonuc": r.get::<_, String>(7),
                   "taraflar": r.get::<_, Value>(8), "gorunmuyor": r.get::<_, bool>(9),
                   // Büroda dosya var ama dava dosyası değil (ör. icra): yalnız gösterilir, eklenmez.
                   "buroda_dava_disi": r.get::<_, Option<i64>>(16).is_some(),
                   "yargi_tahmin": yargi_tahmini(r.get::<_, Option<i16>>(15), &r.get::<_, String>(14), r.get::<_, i32>(12)),
                   "kart": {"dosyaId": r.get::<_, String>(11), "birimId": r.get::<_, String>(10), "birimAdi": mahkeme, "dosyaNo": no,
                            "dosyaTurKod": r.get::<_, i32>(12), "birimTuru3": r.get::<_, String>(13),
                            "birimTuru2": r.get::<_, String>(14)}})
        })
        .collect();
    Ok(Value::Array(l))
}

/// Hukuk mahkemesi türü kodları (yargiBirimleriSorgula yargiTuru 1, canlı keşif 15.12.2026).
const HUKUK_TABLO: &[&str] = &["0926", "0920", "0902", "7710", "7703", "0913", "0925", "0908", "0907", "0906", "0904", "0912"];

/// Duruşmanın dosyası hangi yargı türünde: birim büroda biliniyorsa onunki; UYAP dosya türü 3 "Ceza Dava Dosyası" →
/// ceza, 15 "Hukuk Dava Dosyası" ya da hukuk mahkemesi kodu → hukuk; yoksa bilinmez (kullanıcı seçer). Canlı 15.12.2026:
/// 11 duruşmanın 7'si hukuk (15), 4'ü ceza (3).
pub fn yargi_tahmini(birim_yargi: Option<i16>, birim_turu2: &str, dosya_tur_kod: i32) -> Option<i16> {
    birim_yargi.filter(|y| crate::dava_veri::DAVA_YARGI_TURLERI.iter().any(|(k, _)| k == y)).or(match dosya_tur_kod {
        3 => Some(0),
        15 => Some(1),
        _ => HUKUK_TABLO.contains(&birim_turu2).then_some(1),
    })
}

/// Büroda olmayan duruşmanın dosyasını büroya ekler: künye duruşma satırından (UYAP'a istek yok). Aynı mahkeme +
/// esas no'lu elle kayıt varsa birleşir (`dava_liste::kaydet`); sonra duruşma dosyaya bağlanır. Döner: büro kimliği.
pub fn buroya_ekle<C: GenericClient>(c: &mut C, kayit_id: i64, yargi: Option<i16>) -> Result<i64, String> {
    let mut tx = c.transaction().map_err(hata)?;
    let r = tx
        .query_opt(
            "SELECT u.birim_id, u.mahkeme, u.dosya_no, u.dosya_tur_kod, u.dosya_tur, u.birim_turu2, u.birim_turu3, b.yargi_turu, u.avukat
               FROM uyap_durusma u LEFT JOIN birim b ON b.birim_id = u.birim_id WHERE u.kayit_id = $1",
            &[&kayit_id],
        )
        .map_err(hata)?
        .ok_or("Duruşma bulunamadı; listeyi yeniden UYAP'tan alın.")?;
    let (turu2, turu3): (String, String) = (r.get(5), r.get(6));
    let yargi = yargi
        .filter(|y| crate::dava_veri::DAVA_YARGI_TURLERI.iter().any(|(k, _)| k == y))
        .or_else(|| yargi_tahmini(r.get(7), &turu2, r.get(3)))
        .ok_or("Yargı türü seçilmeli.")?;
    let rec = json!({"birimId": r.get::<_, String>(0), "birimAdi": r.get::<_, String>(1), "dosyaNo": r.get::<_, String>(2),
                     "dosyaTurKod": r.get::<_, i32>(3), "dosyaTur": r.get::<_, String>(4), "birimTuru2": turu2, "birimTuru3": turu3,
                     "dosyaDurumKod": 0, "dosyaDurum": "Açık"});
    let (id, _, _, _) = crate::dava_liste::kaydet(&mut tx, &rec, yargi)?;
    // Satırı yeniden eşle: duruşma kaydı (aynı gün elle girilmişe bağlanır) ve öneriler.
    let s = satir_oku(&mut tx, kayit_id)?;
    let mut o = Ozet::default();
    let durusma = durusma_yaz(&mut tx, id, &s, &mut o)?;
    tx.execute("UPDATE uyap_durusma SET dosya_id = $2, durusma_id = $3 WHERE kayit_id = $1", &[&kayit_id, &id, &durusma]).map_err(hata)?;
    // Aynı dosyanın öbür duruşmaları da bağlansın.
    let digerleri: Vec<i64> = tx
        .query("SELECT kayit_id FROM uyap_durusma WHERE birim_id = $1 AND dosya_no = $2 AND kayit_id <> $3 AND durusma_id IS NULL",
               &[&s.birim_id, &s.dosya_no, &kayit_id])
        .map_err(hata)?
        .iter()
        .map(|r| r.get(0))
        .collect();
    for k in digerleri {
        let s = satir_oku(&mut tx, k)?;
        let d = durusma_yaz(&mut tx, id, &s, &mut o)?;
        tx.execute("UPDATE uyap_durusma SET dosya_id = $2, durusma_id = $3 WHERE kayit_id = $1", &[&k, &id, &d]).map_err(hata)?;
    }
    tx.commit().map_err(hata)?;
    Ok(id)
}

fn satir_oku<C: GenericClient>(c: &mut C, kayit_id: i64) -> Result<Satir, String> {
    let r = c
        .query_one(
            "SELECT birim_id, mahkeme, dosya_no, dosya_tur_kod, dosya_tur, birim_turu2, birim_turu3, tarih_saat, islem_turu,
                    islem_turu_aciklama, islem_sonucu, islem_sonucu_aciklama, taraflar, edurusma, uyap_dosya_id
               FROM uyap_durusma WHERE kayit_id = $1",
            &[&kayit_id],
        )
        .map_err(hata)?;
    Ok(Satir {
        kayit_id, birim_id: r.get(0), mahkeme: r.get(1), dosya_no: r.get(2), dosya_tur_kod: r.get(3), dosya_tur: r.get(4),
        birim_turu2: r.get(5), birim_turu3: r.get(6), tarih_saat: r.get(7), islem_turu: r.get(8), islem_turu_aciklama: r.get(9),
        islem_sonucu: r.get(10), islem_sonucu_aciklama: r.get(11), taraflar: r.get(12), edurusma: r.get(13), uyap_dosya_id: r.get(14),
    })
}

// ── İş (UYAP istekleri) ─────────────────────────────────────────────────────────────────────────

#[derive(Debug, Default)]
pub struct Inner {
    pub ozet: Ozet,
    pub istek: usize,
    pub toplam_istek: usize,
    pub uyarilar: Vec<String>,
}

pub struct Tarama {
    pub ind: Arc<Indirme>,
    pub inner: StdMutex<Inner>,
}

impl Tarama {
    fn new(toplam_istek: usize) -> Arc<Self> {
        let ind = Indirme::new(String::new(), "Duruşma listesi".into(), evrak_toplu::CIKTI_TEK.into(), KAPSAM_TUM.into(), None);
        {
            let mut g = ind.inner.lock().unwrap();
            g.istek_arasi_sn = ISTEK_ARASI_SN;
            g.yavas_en_cok_sn = YAVAS_EN_COK_SN;
            g.oynama_sn = 0.5;
            g.mesaj = "Sırada…".into();
        }
        Arc::new(Self { ind, inner: StdMutex::new(Inner { toplam_istek, ..Default::default() }) })
    }
    pub fn id(&self) -> String {
        self.ind.inner.lock().unwrap().id.clone()
    }
    fn durum(&self) -> String {
        self.ind.inner.lock().unwrap().durum.clone()
    }
    fn durum_mesaj(&self, durum: &str, m: String) {
        let mut g = self.ind.inner.lock().unwrap();
        g.durum = durum.into();
        g.mesaj = m;
    }
    pub fn sozluk(&self) -> Value {
        let (id, durum, mesaj, captcha) = {
            let g = self.ind.inner.lock().unwrap();
            (g.id.clone(), g.durum.clone(), g.mesaj.clone(), g.captcha.clone())
        };
        let g = self.inner.lock().unwrap();
        json!({
            "id": id, "durum": durum, "mesaj": mesaj, "captcha": captcha, "istek": g.istek, "toplam_istek": g.toplam_istek,
            "adet": g.ozet.adet, "eslesen": g.ozet.eslesen, "yeni": g.ozet.yeni, "degisen": g.ozet.degisen, "gorunmeyen": g.ozet.gorunmeyen,
            "uyarilar": g.uyarilar.iter().rev().take(10).rev().collect::<Vec<_>>(),
        })
    }
}

static KAYIT: Lazy<StdMutex<Option<Arc<Tarama>>>> = Lazy::new(|| StdMutex::new(None));

/// İsteklerin gideceği avukat oturumları: tek avukatlı büroda varsayılan (None), çok avukatlıda her biri.
fn avukatlar() -> Vec<Option<String>> {
    let l = crate::uyap_proxy::avukat_oturumlari();
    if l.len() > 1 {
        l.into_iter().map(|(a, _)| Some(a)).collect()
    } else {
        vec![None]
    }
}

fn ozet_metni(o: &Ozet) -> String {
    let mut m = format!("{} duruşma alındı (önümüzdeki {GUN} gün); {} tanesi büro dosyasıyla eşleşti", o.adet, o.eslesen);
    if o.yeni > 0 {
        m += &format!(", {} yeni", o.yeni);
    }
    if o.degisen > 0 {
        m += &format!(", {} değişti", o.degisen);
    }
    m.push('.');
    if o.gorunmeyen > 0 {
        m += &format!(" {} duruşma artık UYAP listesinde görünmüyor.", o.gorunmeyen);
    }
    m
}

async fn calistir(t: Arc<Tarama>) {
    let sonuc: Result<(), String> = async {
        let _sira = evrak_toplu::sira_kilidi().lock().await;
        t.ind.iptal_kontrol()?;
        t.ind.inner.lock().unwrap().durum = CALISIYOR.into();
        let bugun = Local::now().date_naive();
        let alim = Local::now();
        for avukat in avukatlar() {
            t.ind.avukat_ayarla(avukat.clone());
            for aralik in araliklar(bugun) {
                t.ind.iptal_kontrol()?;
                let (b, s) = (aralik.0.format("%d.%m.%Y").to_string(), aralik.1.format("%d.%m.%Y").to_string());
                {
                    let n = t.inner.lock().unwrap().istek + 1;
                    let top = t.inner.lock().unwrap().toplam_istek;
                    t.ind.inner.lock().unwrap().mesaj = format!("Duruşmalar alınıyor ({b} – {s}; istek {n} / {top})…");
                }
                let (_, _, _, veri) = evrak_toplu::_uyap(&t.ind, "POST", UC, Some(&json!({"baslangicTarihi": b, "bitisTarihi": s})), None).await?;
                t.inner.lock().unwrap().istek += 1;
                let veri = veri.unwrap_or(Value::Null);
                if let Some(h) = ["error", "errorCode"].iter().map(|k| metin(&veri, k)).find(|x| !x.is_empty()) {
                    t.inner.lock().unwrap().uyarilar.push(format!("{b} – {s}: UYAP yanıtı: {h}"));
                    continue; // bu aralık okunamadı: görünmeyen işareti de konmaz
                }
                let (satirlar, atlanan) = ayikla(&veri);
                if atlanan > 0 {
                    t.inner.lock().unwrap().uyarilar.push(format!("{b} – {s}: {atlanan} satır okunamadı (kimlik, birim, numara ya da tarih yok)."));
                }
                let av = avukat.clone().unwrap_or_default();
                let o = crate::icra_guncelle::vt(move |c| {
                    let o = kaydet(c, &av, aralik, &satirlar, alim)?;
                    alim_yaz(c, aralik, &o, 1)?;
                    Ok(o)
                })
                .await?;
                let mut g = t.inner.lock().unwrap();
                g.ozet.adet += o.adet;
                g.ozet.eslesen += o.eslesen;
                g.ozet.yeni += o.yeni;
                g.ozet.degisen += o.degisen;
                g.ozet.gorunmeyen += o.gorunmeyen;
            }
        }
        Ok(())
    }
    .await;
    t.ind.inner.lock().unwrap().captcha = None;
    let ozet = ozet_metni(&t.inner.lock().unwrap().ozet);
    match sonuc {
        Err(e) if e.contains("__IPTAL__") || t.ind.inner.lock().unwrap().iptal => t.durum_mesaj(IPTAL, format!("Durduruldu. {ozet}")),
        Err(e) => t.durum_mesaj(HATA, format!("Duruşma listesi alınamadı: {e}")),
        Ok(()) => t.durum_mesaj(BITTI, ozet),
    }
    t.ind.inner.lock().unwrap().bitis = Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0));
}

fn suren(t: &Tarama) -> bool {
    [SIRADA, CALISIYOR, CAPTCHA].contains(&t.durum().as_str())
}

pub fn baslat() -> Arc<Tarama> {
    if let Some(t) = KAYIT.lock().unwrap().as_ref().filter(|t| suren(t)) {
        return t.clone();
    }
    let toplam = avukatlar().len() * araliklar(Local::now().date_naive()).len();
    let t = Tarama::new(toplam);
    *KAYIT.lock().unwrap() = Some(t.clone());
    tokio::spawn(calistir(t.clone()));
    t
}

fn json_resp(status: u16, val: Value) -> (u16, HashMap<String, String>, Vec<u8>) {
    let mut h = HashMap::new();
    h.insert("content-type".to_string(), "application/json; charset=utf-8".to_string());
    (status, h, serde_json::to_vec(&val).unwrap_or_else(|_| b"{}".to_vec()))
}

pub async fn handle_http(method: &str, path: &str, body: &[u8]) -> (u16, HashMap<String, String>, Vec<u8>) {
    let rest = path.trim_start_matches('/').strip_prefix(ON_EK.trim_start_matches('/')).unwrap_or("").trim_matches('/');
    let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    let aktif = KAYIT.lock().unwrap().clone();
    if parts.is_empty() {
        return match method {
            "GET" => {
                let mut d = if crate::veritabani::hazir() {
                    crate::icra_guncelle::vt(|c| durum(c, Local::now())).await.unwrap_or_else(|e| json!({"hata": e}))
                } else {
                    json!({"hata": "Büro veritabanı hazır değil."})
                };
                // Düğmedeki istek sayısı (DESIGN.md: UYAP'a gitmeden önce): avukat oturumu başına 2.
                d["istek"] = json!(avukatlar().len() * araliklar(Local::now().date_naive()).len());
                json_resp(200, json!({"tarama": aktif.map(|t| t.sozluk()), "durum": d}))
            }
            "POST" => json_resp(201, json!({"tarama": baslat().sozluk()})),
            _ => json_resp(405, json!({"error": "Yöntem desteklenmiyor."})),
        };
    }
    if parts[0] == "buroda_olmayan" && method == "GET" {
        let l = crate::icra_guncelle::vt(|c| buroda_olmayanlar(c, Local::now().date_naive())).await;
        return match l {
            Ok(l) => json_resp(200, json!({"liste": l})),
            Err(e) => json_resp(500, json!({"error": e})),
        };
    }
    if parts[0] == "buroya_ekle" && method == "POST" {
        let govde: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        let Some(k) = govde.get("kayit_id").and_then(Value::as_i64) else {
            return json_resp(400, json!({"error": "Duruşma seçilmedi."}));
        };
        let y = govde.get("yargi_turu").and_then(Value::as_i64).and_then(|y| i16::try_from(y).ok());
        return match crate::icra_guncelle::vt(move |c| buroya_ekle(c, k, y)).await {
            Ok(id) => json_resp(200, json!({"ok": true, "id": id})),
            Err(e) => json_resp(400, json!({"error": e})),
        };
    }
    let Some(t) = aktif.filter(|t| t.id() == parts[0]) else {
        return json_resp(404, json!({"error": "İş bulunamadı."}));
    };
    match (parts.get(1).copied().unwrap_or(""), method) {
        ("", "GET") => json_resp(200, json!({"tarama": t.sozluk()})),
        ("iptal", "POST") => {
            t.ind.iptal_et();
            json_resp(200, json!({"tarama": t.sozluk()}))
        }
        ("captcha", "POST") => {
            let govde: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
            let jeton = govde.get("token").and_then(Value::as_str).filter(|j| j.len() < 8192).unwrap_or("");
            if t.durum() == CAPTCHA {
                t.ind.captcha_coz(jeton);
            }
            json_resp(200, json!({"tarama": t.sozluk()}))
        }
        _ => json_resp(405, json!({"error": "Yöntem/eylem desteklenmiyor."})),
    }
}

// ── Testler ─────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn gun(y: i32, a: u32, g: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, a, g).unwrap()
    }

    #[test]
    fn araliklar_otuzar_gun() {
        let l = araliklar(gun(2026, 12, 15));
        assert_eq!(l, vec![(gun(2026, 12, 15), gun(2027, 1, 13)), (gun(2027, 1, 14), gun(2027, 2, 12))]);
        assert!(l.iter().all(|(b, s)| (*s - *b).num_days() < 30), "UYAP sınırı 30 gün");
    }

    #[test]
    fn yarim_gun_ogle() {
        let t = |s: u32, d: u32| gun(2026, 12, 15).and_hms_opt(s, d, 0).unwrap();
        assert_eq!(yarim_gun(t(9, 30)), (t(0, 0), false));
        assert_eq!(yarim_gun(t(11, 59)), (t(0, 0), false));
        assert_eq!(yarim_gun(t(12, 0)), (t(12, 0), true));
        assert_eq!(yarim_gun(t(17, 5)), (t(12, 0), true));
    }

    #[test]
    fn numara_ve_esleme_kurallari() {
        assert_eq!(numaralar("2026/542"), vec![(2026, 542)]);
        assert_eq!(numaralar("2026/5683 - ( 2022/11833 )"), vec![(2026, 5683), (2022, 11833)]);
        assert!(numaralar("542").is_empty());
        assert_eq!((tur_kodu("Duruşma"), tur_kodu("Keşif"), tur_kodu("Ön İnceleme Duruşması")), ("durusma", "kesif", "on_inceleme"));
        assert_eq!((durum_kodu("Günü Verildi"), durum_kodu("Duruşma Devam Ediyor")), ("bekliyor", "bekliyor"));
        assert_eq!((durum_kodu("Duruşma İptal Edildi"), durum_kodu("Düştü")), ("iptal", "dustu"));
        assert_eq!((yargi_tahmini(None, "0921", 3), yargi_tahmini(None, "0920", 0), yargi_tahmini(None, "9999", 0)), (Some(0), Some(1), None));
        assert_eq!(yargi_tahmini(Some(6), "0920", 15), Some(6), "birimin bilinen yargısı önce");
        assert_eq!(yargi_tahmini(Some(2), "0925", 15), Some(1), "icra birimi dava yargısı sayılmaz");
    }

    /// 15.12.2026 canlı yanıtının biçimi (değerler uydurma).
    pub(crate) fn ornek(kayit: i64, birim: &str, no: &str, tarih: &str, sonuc: &str) -> Value {
        json!({"kayitId": kayit, "dosyaId": "\"oturum-kimligi\"", "dosyaNo": no, "dosyaTurKod": 15, "dosyaTurKodAciklama": "Hukuk Dava Dosyası",
               "birimId": birim, "birimOrgKodu": "1.04.071.000.0441", "birimTuru1": "09", "birimTuru2": "0920", "birimTuru3": "0992",
               "yerelBirimAd": "Deneme 5. Asliye Hukuk Mahkemesi", "tarihSaat": tarih, "islemTuru": 0, "islemSonucu": 0, "hakimHeyet": 0,
               "islemTuruAciklama": "Duruşma", "islemSonucuAciklama": sonuc,
               "dosyaTaraflari": [{"isim": "DAVACI KİŞİ", "sifat": "Davacı", "ilkKisiKurumID": 1, "isVekil": false}],
               "izinliHakimList": [], "talepDurumu": "Diğer", "katilButonAktifMi": false, "token": "",
               "isEDurusmaBirimTalepValid": true, "isEDurusmaSaatTalepValid": true, "isEDurusmaGuncellenecek": false})
    }

    #[test]
    fn yanit_ayiklanir() {
        let v = json!([ornek(17653400435, "1017935", "2026/542", "2026-12-15 10:35:00.0", "Duruşma Devam Ediyor"),
                       {"kayitId": 1, "birimId": "", "dosyaNo": "2026/1", "tarihSaat": "2026-12-15 10:00:00.0"},
                       {"kayitId": 2, "birimId": "9", "dosyaNo": "2026/1", "tarihSaat": ""}]);
        let (l, atlanan) = ayikla(&v);
        assert_eq!((l.len(), atlanan), (1, 2));
        let s = &l[0];
        assert_eq!((s.kayit_id, s.birim_turu2.as_str(), s.tarih_saat.to_string().as_str()), (17653400435, "0920", "2026-12-15 10:35:00"));
        assert_eq!((&s.edurusma["talep_durumu"], &s.taraflar[0]["sifat"]), (&json!("Diğer"), &json!("Davacı")));
        assert_eq!(ayikla(&json!({"errorCode": "PRTL_GNL_1-1"})), (vec![], 0));
    }
}

/// Uçtan uca (veritabani::tests::uctan_uca): eşleme, öneriler, tarih kayması, görünmeyen işareti, elle kayda bağlanma,
/// büroda olmayan grup, yarım gün durumu.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    let rec = json!({"dosyaId": "u-dd-1", "birimId": "9901", "birimAdi": "Deneme 5. Asliye Hukuk Mahkemesi", "dosyaNo": "2024/124",
                     "dosyaTurKod": 15, "dosyaTur": "Hukuk Dava Dosyası", "dosyaDurumKod": 0, "birimTuru2": "0992", "birimTuru3": "0992"});
    let (d1, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &rec, Some(1)).unwrap();
    let rec2 = json!({"dosyaId": "u-dd-2", "birimId": "9902", "birimAdi": "Deneme 1. Aile Mahkemesi", "dosyaNo": "2026/5683 - ( 2022/11833 )",
                      "dosyaTurKod": 15, "dosyaTur": "Hukuk Dava Dosyası", "dosyaDurumKod": 0});
    let (d2, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &rec2, Some(1)).unwrap();
    // d2'de elle girilmiş aynı günlük duruşma: UYAP kaydı ona bağlanır, ikinci kayıt açılmaz.
    c.execute("INSERT INTO durusma (dosya_id, tarih, tur) VALUES ($1, '2027-01-05', 'durusma')", &[&d2]).unwrap();
    let aralik = (NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(), NaiveDate::from_ymd_opt(2027, 1, 13).unwrap());
    let alim1 = Local::now() - Duration::hours(2);
    let v = json!([
        tests::ornek(9001, "9901", "2024/124", "2026-12-17 09:45:00.0", "Günü Verildi"),
        tests::ornek(9002, "9902", "2022/11833", "2027-01-05 10:40:00.0", "Günü Verildi"),
        tests::ornek(9003, "9999", "2026/7", "2026-12-24 10:10:00.0", "Günü Verildi"),
    ]);
    let (l, _) = ayikla(&v);
    let o = kaydet(c, "", aralik, &l, alim1).unwrap();
    alim_yaz(c, aralik, &o, 1).unwrap();
    assert_eq!((o.adet, o.eslesen, o.yeni, o.degisen, o.gorunmeyen), (3, 2, 1, 0, 0), "{o:?}");
    let n: i64 = c.query_one("SELECT count(*) FROM durusma WHERE dosya_id = $1", &[&d2]).unwrap().get(0);
    assert_eq!(n, 1, "elle kayda bağlandı");
    let (id1, kaynak): (i64, String) = c.query_one("SELECT id, kaynak FROM durusma WHERE uyap_kayit_id = 9001", &[]).unwrap().pipe(|r| (r.get(0), r.get(1)));
    assert_eq!(kaynak, "uyap");
    let oneri: i64 = c.query_one("SELECT count(*) FROM is_oneri WHERE durusma_id = $1 AND durum = 'bekliyor'", &[&id1]).unwrap().get(0);
    assert_eq!(oneri, 3, "hazırlık, duruşma, sonuç");
    let t2: String = c.query_one("SELECT turu2 FROM birim WHERE birim_id = '9901'", &[]).unwrap().get(0);
    assert_eq!(t2, "0920", "doğru mahkeme türü kodu yazıldı");
    let bo = buroda_olmayanlar(c, aralik.0).unwrap();
    assert_eq!(bo.as_array().unwrap().iter().map(|x| x["kayit_id"].as_i64().unwrap()).collect::<Vec<_>>(), vec![9003]);
    // İkinci alım: 9001'in saati değişti, 9002 listede yok → görünmüyor işareti; öneri tarihi kayar.
    let alim2 = Local::now();
    let (l, _) = ayikla(&json!([tests::ornek(9001, "9901", "2024/124", "2026-12-18 11:00:00.0", "Günü Verildi"),
                                tests::ornek(9003, "9999", "2026/7", "2026-12-24 10:10:00.0", "Günü Verildi")]));
    let o = kaydet(c, "", aralik, &l, alim2).unwrap();
    assert_eq!((o.eslesen, o.yeni, o.degisen, o.gorunmeyen), (1, 0, 1, 1), "{o:?}");
    let (tarih, gorunmuyor): (NaiveDate, bool) = c
        .query_one("SELECT tarih, uyap_gorunmuyor IS NOT NULL FROM durusma WHERE uyap_kayit_id = 9001", &[])
        .unwrap()
        .pipe(|r| (r.get(0), r.get(1)));
    assert_eq!((tarih.to_string().as_str(), gorunmuyor), ("2026-12-18", false));
    let g2: bool = c.query_one("SELECT uyap_gorunmuyor IS NOT NULL FROM durusma WHERE uyap_kayit_id = 9002", &[]).unwrap().get(0);
    assert!(g2, "listeden kaybolan işaretlendi, silinmedi");
    let gun_onerisi: NaiveDate = c
        .query_one("SELECT son_tarih FROM is_oneri WHERE anahtar = $1", &[&format!("durusma:{id1}:gun")])
        .unwrap()
        .get(0);
    assert_eq!(gun_onerisi.to_string(), "2026-12-18", "öneri kaydı");
    // Kullanıcı sonucu yazdıysa (yapıldı) UYAP alımı durumu ve tarihi bozmaz.
    c.execute("UPDATE durusma SET durum = 'yapildi' WHERE id = $1", &[&id1]).unwrap();
    let (l, _) = ayikla(&json!([tests::ornek(9001, "9901", "2024/124", "2026-12-19 11:00:00.0", "Günü Verildi")]));
    kaydet(c, "", aralik, &l, Local::now()).unwrap();
    let (tarih, dr): (NaiveDate, String) = c.query_one("SELECT tarih, durum FROM durusma WHERE id = $1", &[&id1]).unwrap().pipe(|r| (r.get(0), r.get(1)));
    assert_eq!((tarih.to_string().as_str(), dr.as_str()), ("2026-12-18", "yapildi"));
    // Yarım gün durumu: az önce alındı.
    let d = durum(c, Local::now()).unwrap();
    assert_eq!(d["bu_yarim_alindi"], json!(true), "{d}");
    c.execute("DELETE FROM uyap_durusma_alim", &[]).unwrap();
    assert_eq!(durum(c, Local::now()).unwrap()["bu_yarim_alindi"], json!(false));
    // Büroda olmayan duruşmanın dosyası satırdan büroya eklenir (hukuk kodu → yargı tahmini); duruşma bağlanır.
    let bo = buroda_olmayanlar(c, aralik.0).unwrap();
    assert_eq!(bo[0]["yargi_tahmin"], json!(1), "{bo}");
    let yeni = buroya_ekle(c, 9003, None).unwrap();
    let (bag, kaynak): (Option<i64>, String) = c
        .query_one("SELECT u.dosya_id, d.kaynak FROM uyap_durusma u JOIN durusma d ON d.id = u.durusma_id WHERE u.kayit_id = 9003", &[])
        .unwrap()
        .pipe(|r| (r.get(0), r.get(1)));
    assert_eq!((bag, kaynak.as_str()), (Some(yeni), "uyap"));
    assert!(buroda_olmayanlar(c, aralik.0).unwrap().as_array().unwrap().is_empty());
    assert!(buroya_ekle(c, 424242, None).unwrap_err().contains("bulunamadı"));
    let _ = d1;
}

#[cfg(test)]
trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
#[cfg(test)]
impl<T> Pipe for T {}
