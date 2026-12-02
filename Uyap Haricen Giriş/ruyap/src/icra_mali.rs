//! Dosya hesabı ve tahsilat / reddiyat (30.11.2026; dosya penceresi 2. aşama, plan notu `dosya-penceresi.md`).
//!
//! UYAP'ın dosya penceresindeki "Dosya Hesabı" ve "Tahsilat ve Reddiyat Bilgileri" sekmeleri. Toplu alınmaz (≈ 21.000
//! istek olurdu; kullanıcı kararı 29.11.2026): yalnız dosya penceresindeki düğmeyle, tek dosya işinde (`"mali": true`):
//! arama 1 + hesap 1 + tahsilat 1 = **dosya başına 3 istek**. Kayıtlı veri pencere açılınca okunur; UYAP'a istek gitmez.
//!
//! İstek gövdeleri UYAP'ın kendi sayfasındaki gibi (main.js, 30.11.2026): hesap `{dosyaId}`, tahsilat
//! `{dosyaId, dosyaTurKod}`. Yanıtlar:
//!   - hesap: `[{textAlan, degerAlan?, grupId}]` (grup 1 alacak kalemleri, 2 yatan para, 3 bakiye; bazı kalemlerde
//!     `degerAlan` hiç yok — sıfır sayılmaz, boş gösterilir).
//!   - tahsilat: `{tahsilatList, harcList, reddiyatList, toplamTahsilat, toplamreddiyat, haricen, toplamTeminat,
//!     toplamTahsilHarci, toplamKalan, isIcraMi}`. İcra dosyasında satır alanları ceza / hukuktakinden farklı olabilir
//!     (UYAP'ın sayfası tutarı `miktar ?? yatirilanMiktar ?? hesaplamaYapilanTutar ?? tahsilatTutari`, kalanı
//!     `kalanMiktar ?? odenebilirMiktar` diye okuyor); bu yüzden satırın ham hâli de saklanır.

use postgres::GenericClient;
use serde_json::{json, Map, Value};

use crate::icra_guncelle::{dosya_istegi_at, sayfa_gecersiz, vt, Tarama, Uyap};
use crate::icra_tebligat as teb;
use crate::icra_veri::{self as veri, tarih};

pub const HESAP: &str = "dosya_hesap_bilgileri.ajx";
pub const TAHSILAT: &str = "dosya_tahsilat_reddiyat_bilgileri_brd.ajx";
/// Tek dosya işinde bu adımın UYAP isteği (arama hariç).
pub const ISTEK_SAYISI: usize = 2;
/// Dosya safahatı (01.12.2026): UYAP'ın dosya penceresindeki "Safahat" sekmesinin ucu; gövde `{dosyaId}` (UYAP'ın kendi
/// sayfasındaki gibi). Tabloda `islemYapanBirim`, `safahatTarihiSTR`, `safahatTuruAciklama`, `aciklama`,
/// `safahatStatuKodAciklama` gösteriliyor. Dosya başına 1 istek (+ arama).
pub const SAFAHAT: &str = "dosya_safahat_bilgileri_brd.ajx";

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Sayı alanı (sayı ya da "1.234,56" / "1234.56" metni); yoksa None.
fn sayi(v: &Value, a: &str) -> Option<f64> {
    match v.get(a) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => {
            let s = s.trim();
            let s = if s.contains(',') { s.replace('.', "").replace(',', ".") } else { s.to_string() };
            s.parse().ok()
        }
        _ => None,
    }
}

/// İlk bulunan sayı alanı (UYAP'ın kendi sayfasındaki `??` zinciri gibi).
fn ilk_sayi(v: &Value, alanlar: &[&str]) -> Option<f64> {
    alanlar.iter().find_map(|a| sayi(v, a))
}

fn tutar_metni(x: Option<f64>) -> Option<String> {
    x.filter(|x| x.is_finite()).map(|x| format!("{x:.2}"))
}

/// Tahsilat satırının sınıfı: `borc` (borç tahsilatı) ya da `masraf` (dosyaya yapılan ödeme: harç, masraf, avans).
/// harcList her zaman masraftır; tahsilatList'te türü avans / masraf / harç olanlar da (ceza dosyasında "Gider Avansı"
/// tahsilatList'te geliyordu).
pub fn odeme_sinifi(tur: &str, tahsilat_turu: &str) -> &'static str {
    if tur == "harc" {
        return "masraf";
    }
    let t = tahsilat_turu.to_lowercase();
    if ["avans", "masraf", "harç", "harc", "pul"].iter().any(|k| t.contains(k)) {
        "masraf"
    } else {
        "borc"
    }
}

fn alim_yaz<C: GenericClient>(c: &mut C, dosya: i64, alan: &str, toplamlar: Option<&Value>) -> Result<(), String> {
    let sql = format!(
        "INSERT INTO dosya_mali_alim (dosya_id, {alan}, toplamlar) VALUES ($1, now(), $2)
         ON CONFLICT (dosya_id) DO UPDATE SET {alan} = now(), toplamlar = COALESCE($2, dosya_mali_alim.toplamlar)"
    );
    c.execute(&sql, &[&dosya, &toplamlar]).map_err(hata)?;
    Ok(())
}

/// `dosya_hesap_bilgileri` yanıtını yazar (eski kalemler silinir: kalem kümesi zamanla değişebilir). Kalem sayısı döner.
pub fn hesap_kaydet<C: GenericClient>(c: &mut C, dosya: i64, v: &Value) -> Result<usize, String> {
    let liste = v.as_array().ok_or("Dosya hesabı beklenmeyen biçimde geldi (liste değil).")?;
    let mut tx = c.transaction().map_err(hata)?;
    tx.execute("DELETE FROM icra_dosya_hesabi WHERE dosya_id = $1", &[&dosya]).map_err(hata)?;
    let mut n = 0;
    for k in liste {
        let ad = veri::kirp(teb::metin(k, "textAlan").trim(), 120);
        if ad.is_empty() {
            continue;
        }
        let grup = k.get("grupId").and_then(Value::as_i64).unwrap_or(0).clamp(0, i16::MAX as i64) as i16;
        let deger = tutar_metni(sayi(k, "degerAlan"));
        tx.execute(
            "INSERT INTO icra_dosya_hesabi (dosya_id, grup_id, metin_alan, deger_alan, guncelleme)
             VALUES ($1, $2, $3, $4::text::numeric, now())
             ON CONFLICT (dosya_id, metin_alan, grup_id) DO UPDATE SET deger_alan = EXCLUDED.deger_alan, guncelleme = now()",
            &[&dosya, &grup, &ad, &deger],
        )
        .map_err(hata)?;
        n += 1;
    }
    alim_yaz(&mut tx, dosya, "hesap_zamani", None)?;
    tx.commit().map_err(hata)?;
    Ok(n)
}

/// Yazılan satır sayıları: (borç tahsilatı, dosyaya yapılan ödeme, reddiyat).
#[derive(Debug, Default, PartialEq)]
pub struct TahsilatSayisi {
    pub tahsilat: usize,
    pub masraf: usize,
    pub reddiyat: usize,
}

/// `dosya_tahsilat_reddiyat_bilgileri_brd` yanıtını yazar. Dosyanın eski satırları silinir (UYAP'taki hâl esas).
pub fn tahsilat_kaydet<C: GenericClient>(c: &mut C, dosya: i64, v: &Value) -> Result<TahsilatSayisi, String> {
    let o = v.as_object().ok_or("Tahsilat / reddiyat beklenmeyen biçimde geldi (nesne değil).")?;
    if !["tahsilatList", "harcList", "reddiyatList"].iter().any(|a| o.contains_key(*a)) {
        return Err("Tahsilat / reddiyat yanıtında liste yok.".into());
    }
    let liste = |a: &str| o.get(a).and_then(Value::as_array).cloned().unwrap_or_default();
    let toplamlar: Map<String, Value> = o.iter().filter(|(_, d)| !d.is_array() && !d.is_object()).map(|(k, d)| (k.clone(), d.clone())).collect();
    let toplamlar = Value::Object(toplamlar);
    let mut s = TahsilatSayisi::default();
    let mut tx = c.transaction().map_err(hata)?;
    tx.execute("DELETE FROM dosya_tahsilat_harc WHERE dosya_id = $1", &[&dosya]).map_err(hata)?;
    tx.execute("DELETE FROM dosya_reddiyat WHERE dosya_id = $1", &[&dosya]).map_err(hata)?;
    let mut yedek_kimlik: i64 = 0;
    for (tur, anahtar) in [("tahsilat", "tahsilatList"), ("harc", "harcList")] {
        for r in liste(anahtar) {
            let kimlik = r.get("kayitId").or_else(|| r.get("kayitID")).and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok())));
            // Kimliksiz satır da tutulur (eksi sayılı yerel kimlikle); UYAP'ın kalıcı kimliği olmadığı açıkça görünür.
            let kimlik = kimlik.unwrap_or_else(|| {
                yedek_kimlik -= 1;
                yedek_kimlik
            });
            let tahsilat_turu = teb::metin(&r, "tahsilatTuru");
            let tarih_ham = teb::metin(&r, "tahsilatTarihi");
            let yatirilan = tutar_metni(ilk_sayi(&r, &["miktar", "yatirilanMiktar", "tahsilatTutari", "hesaplamaYapilanTutar"]).or(Some(0.0)));
            let hesaplama = tutar_metni(sayi(&r, "hesaplamaYapilanTutar").or(Some(0.0)));
            let kalan = tutar_metni(ilk_sayi(&r, &["kalanMiktar", "odenebilirMiktar"]).or(Some(0.0)));
            let zaman = tarih::metin_coz(&tarih_ham);
            let eklendi = tx
                .execute(
                    "INSERT INTO dosya_tahsilat_harc (dosya_id, tur, kayit_id, makbuz_no, birim_adi, odeyen_kisi, tahsilat_turu,
                         tahsilat_tarihi, tahsilat_zamani, yatirilan_miktar, hesaplama_yapilan_tutar, odenebilir_miktar, ham)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::timestamp, $10::text::numeric, $11::text::numeric, $12::text::numeric, $13)
                     ON CONFLICT (dosya_id, kayit_id) DO NOTHING",
                    &[
                        &dosya,
                        &tur,
                        &kimlik,
                        &veri::kirp(&teb::metin(&r, "makbuzNo"), 40),
                        &veri::kirp(&teb::metin(&r, "birimAdi"), 255),
                        &veri::kirp(&teb::metin(&r, "odeyenKisi"), 255),
                        &veri::kirp(&tahsilat_turu, 120),
                        &veri::kirp(&tarih_ham, 40),
                        &zaman,
                        &yatirilan,
                        &hesaplama,
                        &kalan,
                        &r,
                    ],
                )
                .map_err(hata)?;
            if eklendi > 0 {
                match odeme_sinifi(tur, &tahsilat_turu) {
                    "borc" => s.tahsilat += 1,
                    _ => s.masraf += 1,
                }
            }
        }
    }
    for r in liste("reddiyatList") {
        let tarih_ham = teb::metin(&r, "reddiyatTarihi");
        let zaman = tarih::metin_coz(&tarih_ham);
        tx.execute(
            "INSERT INTO dosya_reddiyat (dosya_id, makbuz_no, durum_aciklama, miktar, birim_adi, odeyen_kisi, reddiyat_nedeni,
                 reddiyat_tarihi, reddiyat_zamani, gelir_vergisi, damga_vergisi, odenecek_miktar, kapattigi_tahsilat_idler, ham)
             VALUES ($1, $2, $3, $4::text::numeric, $5, $6, $7, $8, $9::timestamp, $10::text::numeric, $11::text::numeric,
                     $12::text::numeric, $13, $14)",
            &[
                &dosya,
                &veri::kirp(&teb::metin(&r, "makbuzNo"), 40),
                &veri::kirp(&teb::metin(&r, "durumAciklama"), 120),
                &tutar_metni(sayi(&r, "miktar").or(Some(0.0))),
                &veri::kirp(&teb::metin(&r, "birimAdi"), 255),
                &veri::kirp(&teb::metin(&r, "odeyenKisi"), 255),
                &veri::kirp(&teb::metin(&r, "reddiyatNedeni"), 255),
                &veri::kirp(&tarih_ham, 40),
                &zaman,
                &tutar_metni(sayi(&r, "gelirVergisi").or(Some(0.0))),
                &tutar_metni(sayi(&r, "damgaVergisi").or(Some(0.0))),
                &tutar_metni(ilk_sayi(&r, &["odenecekMiktar", "miktar"]).or(Some(0.0))),
                &veri::kirp(&teb::metin(&r, "kapattigiTahsilatIDler"), 255),
                &r,
            ],
        )
        .map_err(hata)?;
        s.reddiyat += 1;
    }
    alim_yaz(&mut tx, dosya, "tahsilat_zamani", Some(&toplamlar))?;
    tx.commit().map_err(hata)?;
    Ok(s)
}

/// Safahat yanıtındaki satırlar: liste ya da listeyi taşıyan nesne (ilk dizi alanı).
fn safahat_satirlari(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Array(l) => Some(l.clone()),
        Value::Object(o) => o.values().find_map(|x| x.as_array().cloned()),
        _ => None,
    }
}

fn kod(v: &Value, a: &str) -> Option<i32> {
    v.get(a).and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))).and_then(|x| i32::try_from(x).ok())
}

/// `dosya_safahat_bilgileri` yanıtını yazar (eski satırlar silinir: safahat UYAP'ta tam liste olarak gelir). Satır sayısı döner.
pub fn safahat_kaydet<C: GenericClient>(c: &mut C, dosya: i64, v: &Value) -> Result<usize, String> {
    let satirlar = safahat_satirlari(v).ok_or("Safahat beklenmeyen biçimde geldi (liste yok).")?;
    let mut tx = c.transaction().map_err(hata)?;
    tx.execute("DELETE FROM dosya_safahat WHERE dosya_id = $1", &[&dosya]).map_err(hata)?;
    for r in &satirlar {
        let tarih_ham = [teb::metin(r, "safahatTarihiSTR"), teb::metin(r, "safahatTarihi")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
        tx.execute(
            "INSERT INTO dosya_safahat (dosya_id, islem_yapan_birim, safahat_tarihi, safahat_zamani, safahat_turu_kod, safahat_turu_aciklama,
                 aciklama, safahat_statu_kod, safahat_statu_aciklama, personel, ham)
             VALUES ($1, $2, $3, $4::timestamp, $5, $6, $7, $8, $9, $10, $11)",
            &[
                &dosya,
                &veri::kirp(&teb::metin(r, "islemYapanBirim"), 255),
                &veri::kirp(&tarih_ham, 40),
                &tarih::metin_coz(&tarih_ham),
                &kod(r, "safahatTuruKod"),
                &veri::kirp(&teb::metin(r, "safahatTuruAciklama"), 255),
                &teb::metin(r, "aciklama"),
                &kod(r, "safahatStatuKod"),
                &veri::kirp(
                    &[teb::metin(r, "safahatStatuKodAciklama"), teb::metin(r, "safahatStatuAciklama")].into_iter().find(|s| !s.is_empty()).unwrap_or_default(),
                    120,
                ),
                &veri::kirp(&teb::metin(r, "personel"), 120),
                r,
            ],
        )
        .map_err(hata)?;
    }
    alim_yaz(&mut tx, dosya, "safahat_zamani", None)?;
    tx.commit().map_err(hata)?;
    Ok(satirlar.len())
}

/// Tek dosya işinin "Safahat" adımı: 1 istek. Alınamazsa uyarıya yazılır, eski kayıt silinmez.
pub(crate) async fn safahat_adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str) -> Result<(), String> {
    t.asama("safahat", 1);
    t.mesaj_yaz(format!("{etiket}: safahat alınıyor…"));
    let v = dosya_istegi_at(t, u, SAFAHAT, dosya, uyap_id, json!({})).await?;
    match sayfa_gecersiz(&v) {
        Some(neden) => t.uyari(format!("{etiket}: safahat alınamadı ({neden}). Kayıtlı safahat korundu.")),
        None => {
            let v = v.unwrap_or(Value::Null);
            match vt(move |c| safahat_kaydet(c, dosya, &v)).await {
                Ok(n) => t.inner.lock().unwrap().rapor.push(format!("✔ Safahat alındı ({n} kayıt).")),
                Err(e) => t.uyari(format!("{etiket}: {e}")),
            }
        }
    }
    // Arayüz dosya penceresinin kayıtlı verisini (dosya_mali ucu safahatı da taşır) yeniden okur.
    t.inner.lock().unwrap().mali_alindi = true;
    Ok(())
}

/// Dosya penceresi için kayıtlı hesap ve tahsilat / reddiyat (`/__cu__/veri/dosya_mali?dosya=`). UYAP'a gitmez.
pub fn oku<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Value, String> {
    let alim = c
        .query_opt(
            "SELECT to_char(hesap_zamani, 'DD.MM.YYYY HH24:MI'), to_char(tahsilat_zamani, 'DD.MM.YYYY HH24:MI'), toplamlar,
                    to_char(safahat_zamani, 'DD.MM.YYYY HH24:MI')
               FROM dosya_mali_alim WHERE dosya_id = $1",
            &[&dosya],
        )
        .map_err(hata)?;
    let (hesap_zamani, tahsilat_zamani, toplamlar, safahat_zamani): (Option<String>, Option<String>, Option<Value>, Option<String>) =
        alim.map(|s| (s.get(0), s.get(1), s.get(2), s.get(3))).unwrap_or((None, None, None, None));
    let safahat: Vec<Value> = c
        .query(
            "SELECT islem_yapan_birim, safahat_tarihi, to_char(safahat_zamani, 'DD.MM.YYYY HH24:MI'), to_char(safahat_zamani, 'YYYY-MM-DD HH24:MI'),
                    safahat_turu_aciklama, aciklama, safahat_statu_aciklama, personel
               FROM dosya_safahat WHERE dosya_id = $1 ORDER BY safahat_zamani DESC NULLS LAST, id DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            let gun: Option<String> = s.get(2);
            json!({
                "birim": s.get::<_, String>(0), "gun": gun.unwrap_or_else(|| s.get::<_, String>(1)), "sira": s.get::<_, Option<String>>(3),
                "tur": s.get::<_, String>(4), "aciklama": s.get::<_, String>(5), "statu": s.get::<_, String>(6), "personel": s.get::<_, String>(7),
            })
        })
        .collect();
    let hesap: Vec<Value> = c
        .query("SELECT grup_id, metin_alan, deger_alan::float8 FROM icra_dosya_hesabi WHERE dosya_id = $1 ORDER BY grup_id, id", &[&dosya])
        .map_err(hata)?
        .iter()
        .map(|s| json!({"grup": s.get::<_, i16>(0), "ad": s.get::<_, String>(1), "tutar": s.get::<_, Option<f64>>(2)}))
        .collect();
    let tahsilat: Vec<Value> = c
        .query(
            "SELECT tur, kayit_id, makbuz_no, birim_adi, odeyen_kisi, tahsilat_turu, tahsilat_tarihi,
                    to_char(tahsilat_zamani, 'DD.MM.YYYY HH24:MI'), to_char(tahsilat_zamani, 'YYYY-MM-DD HH24:MI'),
                    yatirilan_miktar::float8, hesaplama_yapilan_tutar::float8, odenebilir_miktar::float8, ham
               FROM dosya_tahsilat_harc WHERE dosya_id = $1 ORDER BY tahsilat_zamani DESC NULLS LAST, id",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            let tur: String = s.get(0);
            let tahsilat_turu: String = s.get(5);
            let ham: Option<Value> = s.get(12);
            let ham = ham.unwrap_or(Value::Null);
            let gun: Option<String> = s.get(7);
            json!({
                "tur": tur, "sinif": odeme_sinifi(&tur, &tahsilat_turu), "kayit": s.get::<_, i64>(1),
                "makbuz": s.get::<_, String>(2), "birim": s.get::<_, String>(3), "odeyen": s.get::<_, String>(4),
                "tahsilat_turu": tahsilat_turu, "gun": gun.unwrap_or_else(|| s.get::<_, String>(6)), "sira": s.get::<_, Option<String>>(8),
                "tutar": s.get::<_, f64>(9), "hesaplama": s.get::<_, f64>(10), "kalan": s.get::<_, f64>(11),
                "tahsil_harci": sayi(&ham, "tahsilHarci"), "dosya_no": teb::metin(&ham, "dosyaNo"),
            })
        })
        .collect();
    let reddiyat: Vec<Value> = c
        .query(
            "SELECT makbuz_no, durum_aciklama, miktar::float8, birim_adi, odeyen_kisi, reddiyat_nedeni, reddiyat_tarihi,
                    to_char(reddiyat_zamani, 'DD.MM.YYYY HH24:MI'), to_char(reddiyat_zamani, 'YYYY-MM-DD HH24:MI'),
                    gelir_vergisi::float8, damga_vergisi::float8, odenecek_miktar::float8
               FROM dosya_reddiyat WHERE dosya_id = $1 ORDER BY reddiyat_zamani DESC NULLS LAST, id",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            let gun: Option<String> = s.get(7);
            json!({
                "makbuz": s.get::<_, String>(0), "durum": s.get::<_, String>(1), "miktar": s.get::<_, f64>(2),
                "birim": s.get::<_, String>(3), "kisi": s.get::<_, String>(4), "neden": s.get::<_, String>(5),
                "gun": gun.unwrap_or_else(|| s.get::<_, String>(6)), "sira": s.get::<_, Option<String>>(8),
                "gelir_vergisi": s.get::<_, f64>(9), "damga_vergisi": s.get::<_, f64>(10), "odenecek": s.get::<_, f64>(11),
            })
        })
        .collect();
    // UYAP'ın satırlarda verdiği alan ADLARI (değerleri değil): icra dosyasındaki alan kümesi canlıda doğrulanırken bakılır.
    let alanlar = |sql: &str, c: &mut C| -> Result<Vec<String>, String> {
        Ok(c.query(sql, &[&dosya]).map_err(hata)?.iter().map(|s| s.get::<_, String>(0)).collect())
    };
    let ham_alanlar = json!({
        "tahsilat": alanlar("SELECT DISTINCT jsonb_object_keys(ham) FROM dosya_tahsilat_harc WHERE dosya_id = $1 AND jsonb_typeof(ham) = 'object' ORDER BY 1", c)?,
        "reddiyat": alanlar("SELECT DISTINCT jsonb_object_keys(ham) FROM dosya_reddiyat WHERE dosya_id = $1 AND jsonb_typeof(ham) = 'object' ORDER BY 1", c)?,
    });
    Ok(json!({
        "alim": {"hesap": hesap_zamani, "tahsilat": tahsilat_zamani, "toplamlar": toplamlar, "safahat": safahat_zamani},
        "hesap": hesap, "tahsilat": tahsilat, "reddiyat": reddiyat, "safahat": safahat, "ham_alanlar": ham_alanlar,
    }))
}

/// Tek dosya işinin "Dosya hesabı ve tahsilatlar" adımı: 2 istek (hesap, tahsilat / reddiyat). Biri alınamazsa öteki
/// yine denenir; alınamayan uyarıya yazılır, eski kayıt silinmez.
pub(crate) async fn mali_adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str) -> Result<(), String> {
    t.asama("mali", ISTEK_SAYISI);
    t.mesaj_yaz(format!("{etiket}: dosya hesabı alınıyor…"));
    let v = dosya_istegi_at(t, u, HESAP, dosya, uyap_id, json!({})).await?;
    match sayfa_gecersiz(&v) {
        Some(neden) => t.uyari(format!("{etiket}: dosya hesabı alınamadı ({neden}). Kayıtlı hesap korundu.")),
        None => {
            let v = v.unwrap_or(Value::Null);
            match vt(move |c| hesap_kaydet(c, dosya, &v)).await {
                Ok(n) => t.inner.lock().unwrap().rapor.push(format!("✔ Dosya hesabı alındı ({n} kalem).")),
                Err(e) => t.uyari(format!("{etiket}: {e}")),
            }
        }
    }
    t.ind.iptal_kontrol()?;
    t.mesaj_yaz(format!("{etiket}: tahsilat ve reddiyatlar alınıyor…"));
    let tur_kod: i32 = vt(move |c| {
        Ok(c.query_opt("SELECT tur_kod FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.map(|s| s.get::<_, i32>(0)).unwrap_or(0))
    })
    .await?;
    let v = dosya_istegi_at(t, u, TAHSILAT, dosya, uyap_id, json!({"dosyaTurKod": tur_kod})).await?;
    match sayfa_gecersiz(&v) {
        Some(neden) => t.uyari(format!("{etiket}: tahsilat / reddiyat alınamadı ({neden}). Kayıtlı bilgi korundu.")),
        None => {
            let v = v.unwrap_or(Value::Null);
            match vt(move |c| tahsilat_kaydet(c, dosya, &v)).await {
                Ok(s) => t.inner.lock().unwrap().rapor.push(format!(
                    "✔ Tahsilat ve reddiyat alındı: {} borç tahsilatı, {} dosyaya yapılan ödeme, {} reddiyat.",
                    s.tahsilat, s.masraf, s.reddiyat
                )),
                Err(e) => t.uyari(format!("{etiket}: {e}")),
            }
        }
    }
    t.inner.lock().unwrap().mali_alindi = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siniflama_ve_sayi() {
        assert_eq!(odeme_sinifi("harc", "Haricen Tahsilat"), "masraf");
        assert_eq!(odeme_sinifi("tahsilat", "Gider Avansı"), "masraf");
        assert_eq!(odeme_sinifi("tahsilat", "Haricen Tahsilat"), "borc");
        assert_eq!(odeme_sinifi("tahsilat", ""), "borc");
        let r = json!({"a": "1.234,56", "b": 12.5, "c": "7.25", "d": null});
        assert_eq!(sayi(&r, "a"), Some(1234.56));
        assert_eq!(sayi(&r, "b"), Some(12.5));
        assert_eq!(sayi(&r, "c"), Some(7.25));
        assert_eq!(sayi(&r, "d"), None);
        assert_eq!(ilk_sayi(&r, &["yok", "d", "c"]), Some(7.25));
        assert_eq!(tutar_metni(Some(3.0)), Some("3.00".into()));
    }
}

/// Uçtan uca sınama (`veritabani::tests::uctan_uca` içinden): hesap ve tahsilat yazma / okuma.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client, dosya: i64) {
    let hesap = json!([
        {"textAlan": "Takipte Kesinlesen Miktar", "degerAlan": 3762.9, "grupId": 1},
        {"textAlan": "Basvurma Harci", "grupId": 1},
        {"textAlan": "Yatan Para", "degerAlan": 0, "grupId": 2},
        {"textAlan": "Bakiye Borç Miktari", "degerAlan": 8923.97, "grupId": 3}
    ]);
    assert_eq!(hesap_kaydet(c, dosya, &hesap).unwrap(), 4);
    assert_eq!(hesap_kaydet(c, dosya, &json!([{"textAlan": "Toplam Alacak", "degerAlan": "1.000,50", "grupId": 1}])).unwrap(), 1, "eski kalemler silinir");
    let tahsilat = json!({
        "tahsilatList": [
            {"makbuzNo": "1", "tahsilatTuru": "Haricen Tahsilat", "tahsilatTarihi": "Mar 13, 2026 11:44:45 AM", "tahsilatTutari": 500, "kalanMiktar": 450, "tahsilHarci": 22.75, "kayitID": 77},
            {"makbuzNo": "2", "tahsilatTuru": "Gider Avansı", "tahsilatTarihi": "14.03.2026 09:00", "yatirilanMiktar": 100, "odenebilirMiktar": 100}
        ],
        "harcList": [{"makbuzNo": "3", "tahsilatTuru": "Başvurma Harcı", "tahsilatTarihi": "Mar 10, 2026 10:00:00 AM", "yatirilanMiktar": 427.6, "kayitId": 78}],
        "reddiyatList": [{"makbuzNo": "4", "durumAciklama": "Ödemesi Yapıldı", "miktar": 15, "reddiyatNedeni": "Posta Masrafı", "reddiyatTarihi": "Mar 18, 2026 9:27:44 AM", "odenecekMiktar": 15}],
        "toplamTahsilat": 600, "toplamreddiyat": 15, "haricen": 0, "toplamKalan": 585, "isIcraMi": true
    });
    let s = tahsilat_kaydet(c, dosya, &tahsilat).unwrap();
    assert_eq!(s, TahsilatSayisi { tahsilat: 1, masraf: 2, reddiyat: 1 });
    assert!(tahsilat_kaydet(c, dosya, &json!({"x": 1})).is_err(), "listesiz yanıt yazılmaz");
    let o = oku(c, dosya).unwrap();
    assert_eq!(o["hesap"].as_array().unwrap().len(), 1);
    assert_eq!(o["hesap"][0]["tutar"], json!(1000.5));
    assert!(o["alim"]["hesap"].is_string() && o["alim"]["tahsilat"].is_string());
    assert_eq!(o["alim"]["toplamlar"]["toplamKalan"], json!(585));
    let t = o["tahsilat"].as_array().unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!(t[0]["makbuz"], "2", "en yeni üstte");
    let h = t.iter().find(|x| x["makbuz"] == "1").unwrap();
    assert_eq!((h["sinif"].as_str(), h["tutar"].as_f64(), h["kalan"].as_f64(), h["tahsil_harci"].as_f64(), h["kayit"].as_i64()),
               (Some("borc"), Some(500.0), Some(450.0), Some(22.75), Some(77)));
    assert_eq!(h["gun"], "13.03.2026 11:44");
    assert!(t.iter().find(|x| x["makbuz"] == "2").unwrap()["kayit"].as_i64().unwrap() < 0, "kimliksiz satır eksi yerel kimlikle");
    assert_eq!(o["reddiyat"][0]["odenecek"], json!(15.0));
    assert!(o["ham_alanlar"]["tahsilat"].as_array().unwrap().contains(&json!("tahsilatTutari")), "{}", o["ham_alanlar"]);
    assert!(o["ham_alanlar"]["reddiyat"].as_array().unwrap().contains(&json!("reddiyatNedeni")));
    // Yeniden alınca eski satırlar silinir.
    let s = tahsilat_kaydet(c, dosya, &json!({"tahsilatList": [], "toplamTahsilat": 0})).unwrap();
    assert_eq!(s, TahsilatSayisi::default());
    let o = oku(c, dosya).unwrap();
    assert!(o["tahsilat"].as_array().unwrap().is_empty() && o["reddiyat"].as_array().unwrap().is_empty());
    assert_eq!(o["alim"]["toplamlar"]["toplamTahsilat"], json!(0));
}
