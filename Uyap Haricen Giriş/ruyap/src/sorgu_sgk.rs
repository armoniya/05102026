//! Borçlu sorgusu, 3. aşama: SGK (28.11.2026, şema 0026). UYAP istekleri `borclu_sorgu::sorgu_adimi`nda.
//!
//! SGK iki ayrı sorgudur (kullanıcı kararı 28.11.2026):
//!   * **SGK sorgusu** (`sgk`): 7 alt sorgu, kullanıcı hangilerinin yapılacağını seçer (her biri ayrı istek ve süre).
//!     Canlı ölçüm (28.11.2026, 8 dosya × 7): hiçbiri ücretsiz sorgu hakkını düşürmez.
//!   * **SGK Haciz** (`sgk_haciz`): haczedilebilir SGK kayıt türleri; 1 hak düşürür. UYAP "talep eklenebilir" (show)
//!     dediği türlerde SGK Mosip haczi talebine izin verir.
//!
//! Kaynaklar arası tutarsızlıkta (ör. Bağkur tescilinde terk, SGK Haciz'de "Bağ-Kur Sigortalı Aktif") veriler
//! birleştirilmez; her alt sorgu kendi satırlarıyla saklanır. İşveren dosyaya taraf olarak eklenmez; işveren rehberi
//! (`isveren`, `borclu_isveren`) tutulur: borçlu iş değiştirebilir, işveren maaş kesintisi öder (ileride tahsilat eşleşmesi).

use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_dosyalar::ad_anahtari;
use crate::icra_guncelle::sayfa_gecersiz;
use crate::icra_tebligat as teb;
use crate::icra_veri::kirp;
use crate::sorgu_varlik::an_coz;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

fn m(v: &Value, a: &str) -> String {
    match &v[a] {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn gun(v: &Value, a: &str) -> Option<chrono::NaiveDate> {
    an_coz(&m(v, a)).map(|x| x.date())
}

fn tutar(v: &Value, a: &str) -> Option<String> {
    let x = &v[a];
    x.as_f64()
        .or_else(|| x.as_str().and_then(|s| s.trim().replace('.', "").replace(',', ".").parse().ok()))
        .map(|f| format!("{f:.2}"))
}

/// Alt sorgu: (kod, UYAP ucu, ekrandaki ad, kapsam).
pub const ALT_SORGULAR: &[(&str, &str, &str, &str)] = &[
    ("ssk_calisan", "borclu_bilgileri_goruntule_sgk_sskCalisaniBilgileri.ajx", "SSK Çalışanı (4/A)", "4A"),
    ("kamu_calisan", "borclu_bilgileri_goruntule_sgk_kamuCalisaniBilgileri.ajx", "Kamu Çalışanı (4/C)", "4C"),
    ("ssk_emekli", "borclu_bilgileri_goruntule_sgk_sskEmekliBilgileri.ajx", "SSK Emeklisi (4/A)", "4A"),
    ("kamu_emekli", "borclu_bilgileri_goruntule_sgk_kamuEmekliBilgileri.ajx", "Kamu Emeklisi (4/C)", "4C"),
    ("bagkur_calisan", "borclu_bilgileri_goruntule_sgk_bagkurCalisaniBilgileri.ajx", "Bağkur Çalışanı (4/B)", "4B"),
    ("bagkur_emekli", "borclu_bilgileri_goruntule_sgk_bagkurEmekliBilgileri.ajx", "Bağkur Emeklisi (4/B)", "4B"),
    ("isyeri", "borclu_bilgileri_goruntule_sgk_isYeriBilgileri.ajx", "SSK İş Yeri Bilgisi", ""),
];
pub const SGK_HACIZ: &str = "borclu_bilgileri_goruntule_sgk_haciz.ajx";

pub fn alt_bul(kod: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    ALT_SORGULAR.iter().find(|a| a.0 == kod)
}

/// Dizi ya da tek nesne → satırlar (UYAP bazı alanları tek kayıtta nesne, çok kayıtta dizi döndürür).
fn satirlar(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.iter().filter(|x| x.is_object()).cloned().collect(),
        Value::Object(_) => vec![v.clone()],
        _ => Vec::new(),
    }
}

/// Alt sorgu yanıtının kayıt satırları (emeklilik / tescil / iş yeri listeleri; çalışma kaydının kendisi).
fn alt_satirlari(alt: &str, sd: &Value) -> Vec<Value> {
    match alt {
        "ssk_calisan" => {
            if sd.get("sicilNo").is_some() || sd.get("isyeriBilgileri").is_some() {
                vec![sd.clone()]
            } else {
                Vec::new()
            }
        }
        "kamu_calisan" => {
            if sd.get("kurum").is_some() {
                vec![sd.clone()]
            } else {
                satirlar(&sd["kamuCalisanKaydi"])
            }
        }
        "kamu_emekli" => satirlar(&sd["emekliKaydi4C"]),
        "ssk_emekli" => {
            let a = satirlar(&sd["emekliKaydi4A"]);
            if a.is_empty() {
                satirlar(&sd["emekliKaydi4a"])
            } else {
                a
            }
        }
        "bagkur_calisan" => satirlar(&sd["tescilKaydi4B"]),
        "bagkur_emekli" => satirlar(&sd["emekliKaydi4B"]),
        "isyeri" => {
            let mut a = satirlar(&sd["isyerleri"]);
            a.extend(satirlar(&sd["yoneticiler"]));
            a
        }
        _ => Vec::new(),
    }
}

/// Alt sorgu sonucu: (var | yok | hata | reddedildi, mesaj). UYAP'ın sorguSonucu işaretine güvenilmez (iş yeri sorgusu
/// kayıt yokken de true); içerik esas.
pub fn alt_sonucu(alt: &str, v: &Option<Value>) -> (&'static str, String) {
    if let Some(n) = sayfa_gecersiz(v) {
        let kod = v.as_ref().map(|x| teb::metin(x, "errorCode")).unwrap_or_default();
        return (if kod == crate::borclu_sorgu::KESINLESMEMIS_KODU { "reddedildi" } else { "hata" }, n);
    }
    let sd = &v.as_ref().expect("yanıt var")["sorguSonucDVO"];
    // "Kayıt yok": {errorCode: "PRTL_GNL_1-1", params: ["Borçlunun 4/A (SSK) kapsamında aktif bir … bulunmamaktadır."]}
    if let Some(p) = sd["params"].as_array() {
        return ("yok", p.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "));
    }
    if alt_satirlari(alt, sd).is_empty() {
        let mesaj = [m(sd, "isyeriHataMesaji"), m(sd, "errorMsg"), m(sd, "hataMesaji")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
        return ("yok", mesaj);
    }
    ("var", String::new())
}

/// Saklanacak ham yanıt: borçlu / dosya özeti / sorgulayan çıkarılır.
fn ham_temizle(v: &Value) -> Value {
    crate::borclu_sorgu::sonuc_temizle(v)
}

// ── İşveren rehberi ─────────────────────────────────────────────────────────────────────────────

/// İşvereni rehbere yazar (yoksa ekler, varsa bilgilerini tamamlar). Döner: işveren kimliği; kimliksiz ve adsızsa None.
#[allow(clippy::too_many_arguments)]
pub fn isveren_yaz<C: GenericClient>(
    c: &mut C,
    tur: &str,
    unvan: &str,
    vergi: &str,
    sicil: &str,
    adres: &str,
    il: &str,
    ilce: &str,
) -> Result<Option<i64>, String> {
    let unvan = unvan.split_whitespace().collect::<Vec<_>>().join(" ");
    let anahtar = if !vergi.trim().is_empty() {
        format!("vergi:{}", vergi.trim())
    } else if !sicil.trim().is_empty() {
        format!("sicil:{}", sicil.trim())
    } else if !unvan.is_empty() {
        format!("{}:{}", if tur == "kamu" { "kamu" } else { "ad" }, ad_anahtari(&unvan))
    } else {
        return Ok(None);
    };
    let id: i64 = c
        .query_one(
            "INSERT INTO isveren (anahtar, tur, unvan, vergi_no, sicil_no, adres, il, ilce) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (anahtar) DO UPDATE SET
                 unvan = CASE WHEN EXCLUDED.unvan <> '' THEN EXCLUDED.unvan ELSE isveren.unvan END,
                 vergi_no = CASE WHEN EXCLUDED.vergi_no <> '' THEN EXCLUDED.vergi_no ELSE isveren.vergi_no END,
                 sicil_no = CASE WHEN EXCLUDED.sicil_no <> '' THEN EXCLUDED.sicil_no ELSE isveren.sicil_no END,
                 adres = CASE WHEN EXCLUDED.adres <> '' THEN EXCLUDED.adres ELSE isveren.adres END,
                 il = CASE WHEN EXCLUDED.il <> '' THEN EXCLUDED.il ELSE isveren.il END,
                 ilce = CASE WHEN EXCLUDED.ilce <> '' THEN EXCLUDED.ilce ELSE isveren.ilce END,
                 son_gorulme = now()
             RETURNING id",
            &[&kirp(&anahtar, 400), &tur, &kirp(&unvan, 400), &kirp(vergi.trim(), 20), &kirp(sicil.trim(), 60), &adres.trim(), &kirp(il.trim(), 60), &kirp(ilce.trim(), 60)],
        )
        .map_err(hata)?
        .get(0);
    Ok(Some(id))
}

/// Borçlu (kişi) ↔ işveren bağı; aynı kapsamda varsa tarihleri ve son görülmeyi günceller.
#[allow(clippy::too_many_arguments)]
fn borclu_isveren_yaz<C: GenericClient>(
    c: &mut C,
    taraf: i64,
    isveren: i64,
    kapsam: &str,
    giris: Option<chrono::NaiveDate>,
    cikis: Option<chrono::NaiveDate>,
    donem: &str,
    araci: &str,
    asil: Option<i64>,
    unvan: &str,
    sorgu: i64,
) -> Result<(), String> {
    c.execute(
        "INSERT INTO borclu_isveren (taraf_id, isveren_id, kapsam, ise_giris, isten_cikis, donem, araci_turu, asil_isveren_id, unvan, son_sorgu_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT ON CONSTRAINT uq_borclu_isveren DO UPDATE SET
             ise_giris = COALESCE(EXCLUDED.ise_giris, borclu_isveren.ise_giris), isten_cikis = EXCLUDED.isten_cikis,
             donem = EXCLUDED.donem, araci_turu = EXCLUDED.araci_turu, asil_isveren_id = EXCLUDED.asil_isveren_id,
             unvan = EXCLUDED.unvan, son_gorulme = now(), son_sorgu_id = EXCLUDED.son_sorgu_id",
        &[&taraf, &isveren, &kapsam, &giris, &cikis, &kirp(donem, 20), &kirp(araci, 40), &asil, &kirp(unvan, 200), &sorgu],
    )
    .map_err(hata)?;
    Ok(())
}

// ── Kayıt ───────────────────────────────────────────────────────────────────────────────────────

/// SGK sorgusunun alt sonuçlarını yazar: her alt sorgu → `sorgu_sgk_alt` + kendi tablosu; işverenler rehbere.
pub fn sgk_yaz<C: GenericClient>(c: &mut C, sorgu: i64, bag: i64, altlar: &[(String, Option<Value>)]) -> Result<(), String> {
    let taraf: i64 = c.query_one("SELECT taraf_id FROM dosya_taraf WHERE id = $1", &[&bag]).map_err(hata)?.get(0);
    for (alt, v) in altlar {
        let (durum, mesaj) = alt_sonucu(alt, v);
        let sorgu_tarihi = v.as_ref().map(|x| teb::metin(x, "sorguTarihi")).unwrap_or_default();
        let alt_id: i64 = c
            .query_one(
                "INSERT INTO sorgu_sgk_alt (sorgu_id, alt_tur, durum, mesaj, sorgu_tarihi, ham) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
                &[&sorgu, &alt.as_str(), &durum, &mesaj, &kirp(&sorgu_tarihi, 40), &v.as_ref().map(ham_temizle)],
            )
            .map_err(hata)?
            .get(0);
        if durum != "var" {
            continue;
        }
        let sd = &v.as_ref().expect("var ise yanıt var")["sorguSonucDVO"];
        let kapsam = alt_bul(alt).map(|a| a.3).unwrap_or("");
        match alt.as_str() {
            "ssk_calisan" => {
                let sicil = m(sd, "sicilNo");
                let ilk = gun(sd, "ilkIseGirisTarihi");
                for i in satirlar(&sd["isyeriBilgileri"]) {
                    let asil = if !m(&i, "asilIsverenUnvan").is_empty() || !m(&i, "asilIsverenVergiNo").is_empty() {
                        isveren_yaz(c, "ozel", &m(&i, "asilIsverenUnvan"), &m(&i, "asilIsverenVergiNo"), &m(&i, "asilIsverenSicilNo"), &m(&i, "asilIsverenAdres"), "", "")?
                    } else {
                        None
                    };
                    let isv = isveren_yaz(c, "ozel", &m(&i, "isyeriUnvan"), &m(&i, "vergiNo"), &m(&i, "isyeriSicilNo"), &m(&i, "isyeriAdresi"), "", "")?;
                    c.execute(
                        "INSERT INTO sorgu_sgk_calisma (alt_id, kapsam, sicil_no, ilk_ise_giris, isyeri_unvan, isyeri_adresi, isyeri_sicil_no, vergi_no,
                            isveren_tckn, donem, son_ise_giris, isten_cikis, araci_turu, asil_isveren_unvan, asil_isveren_adres, asil_isveren_sicil_no,
                            asil_isveren_vergi_no, isveren_id)
                         VALUES ($1, '4A', $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
                        &[&alt_id, &kirp(&sicil, 40), &ilk, &kirp(&m(&i, "isyeriUnvan"), 400), &m(&i, "isyeriAdresi"), &kirp(&m(&i, "isyeriSicilNo"), 60),
                          &kirp(&m(&i, "vergiNo"), 20), &kirp(&m(&i, "mernisNo"), 20), &kirp(&m(&i, "donem"), 20), &gun(&i, "sonIseGirisTarihi"),
                          &gun(&i, "istenCikisTarihi"), &kirp(&m(&i, "araciTuru"), 40), &kirp(&m(&i, "asilIsverenUnvan"), 400), &m(&i, "asilIsverenAdres"),
                          &kirp(&m(&i, "asilIsverenSicilNo"), 60), &kirp(&m(&i, "asilIsverenVergiNo"), 20), &isv],
                    )
                    .map_err(hata)?;
                    if let Some(isv) = isv {
                        borclu_isveren_yaz(c, taraf, isv, "4A", gun(&i, "sonIseGirisTarihi").or(ilk), gun(&i, "istenCikisTarihi"), &m(&i, "donem"),
                                           &m(&i, "araciTuru"), asil, "", sorgu)?;
                    }
                }
            }
            "kamu_calisan" => {
                for k in alt_satirlari(alt, sd) {
                    let isv = isveren_yaz(c, "kamu", &m(&k, "kurum"), "", "", "", &m(&k, "kurumIl"), &m(&k, "kurumIlce"))?;
                    c.execute(
                        "INSERT INTO sorgu_sgk_calisma (alt_id, kapsam, son_ise_giris, kurum, kurum_il, kurum_ilce, unvan, durum_kapsami, durum_aciklamasi, isveren_id)
                         VALUES ($1, '4C', $2, $3, $4, $5, $6, $7, $8, $9)",
                        &[&alt_id, &gun(&k, "iseBaslamaTarihi"), &kirp(&m(&k, "kurum"), 400), &kirp(&m(&k, "kurumIl"), 60), &kirp(&m(&k, "kurumIlce"), 60),
                          &kirp(&m(&k, "unvan"), 200), &kirp(&m(&k, "durumKapsami"), 200), &m(&k, "durumAciklamasi"), &isv],
                    )
                    .map_err(hata)?;
                    if let Some(isv) = isv {
                        borclu_isveren_yaz(c, taraf, isv, "4C", gun(&k, "iseBaslamaTarihi"), None, "", "", None, &m(&k, "unvan"), sorgu)?;
                    }
                }
            }
            "ssk_emekli" | "kamu_emekli" | "bagkur_emekli" => {
                for e in alt_satirlari(alt, sd) {
                    let derece = [m(&e, "derece"), m(&e, "kademe")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("/");
                    let aylik_turu = [m(&e, "aylikTur"), m(&e, "aylikNevi")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
                    let durum_ = [m(&e, "aylikDurumu"), m(&e, "durum")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
                    let baslangic = gun(&e, "aylikBaslangicTarihi").or_else(|| gun(&e, "aylikBaslamaTarihi"));
                    let tahsis = [m(&e, "tahsisNo"), m(&e, "tahsisDosyaNo")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
                    c.execute(
                        "INSERT INTO sorgu_sgk_emeklilik (alt_id, kapsam, sicil_no, tahsis_no, aylik_baslangic, unvan, yakinlik, derece_kademe, banka, banka_il,
                            sube, aylik_turu, pay, payda, aylik_durumu, aylik_periyot, aylik, brut_aylik, ek_odeme, saglik_kesintisi, kesinti, toplam,
                            aylik_gelir_katsayisi, odeme_donemi, tahsis_il, donem, ham)
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17::text::numeric, $18::text::numeric,
                                 $19::text::numeric, $20::text::numeric, $21::text::numeric, $22::text::numeric, $23, $24, $25, $26, $27)",
                        &[&alt_id, &kapsam, &kirp(&m(&e, "sicilNo"), 40), &kirp(&tahsis, 40), &baslangic, &kirp(&m(&e, "unvan"), 200), &kirp(&m(&e, "yakinlik"), 60),
                          &kirp(&derece, 20), &kirp(&m(&e, "bankaAdi"), 200), &kirp(&m(&e, "bankaIli"), 60), &kirp(&m(&e, "subeAdi"), 200), &kirp(&aylik_turu, 200),
                          &kirp(&m(&e, "pay"), 20), &kirp(&m(&e, "payda"), 20), &kirp(&durum_, 100), &kirp(&m(&e, "aylikPeriyot"), 60), &tutar(&e, "aylik"),
                          &tutar(&e, "brutAylik"), &tutar(&e, "ekOdemeTutari"), &tutar(&e, "saglikKesintiTutari"), &tutar(&e, "kesinti"), &tutar(&e, "toplam"),
                          &kirp(&m(&e, "aylikGelirKatSayisi"), 40), &kirp(&m(&e, "odemeDonemi"), 40), &kirp(&m(&e, "tahsisIlAdi"), 60), &kirp(&m(&e, "donem"), 20), &e],
                    )
                    .map_err(hata)?;
                }
            }
            "bagkur_calisan" => {
                for b in alt_satirlari(alt, sd) {
                    c.execute(
                        "INSERT INTO sorgu_sgk_bagkur (alt_id, bag_no, tescil_tarihi, terk_tarihi, terk_aciklama, meslek_il, meslek_ilce)
                         VALUES ($1, $2, $3, $4, $5, $6, $7)",
                        &[&alt_id, &kirp(&m(&b, "bagNo"), 30), &gun(&b, "tescilTarihi"), &gun(&b, "terkTarihi"), &kirp(&m(&b, "terkAciklama"), 200),
                          &kirp(&m(&b, "meslekIli"), 60), &kirp(&m(&b, "meslekIlcesi"), 60)],
                    )
                    .map_err(hata)?;
                }
            }
            "isyeri" => {
                for i in satirlar(&sd["isyerleri"]) {
                    let iy: i64 = c
                        .query_one(
                            "INSERT INTO sorgu_sgk_isyeri (alt_id, sira_no, unvan, il, eski_sube, yeni_sube, mahiyet, adres)
                             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
                            &[&alt_id, &kirp(&m(&i, "siraNo"), 30), &kirp(&m(&i, "unvan"), 400), &kirp(&m(&i, "il"), 10), &kirp(&m(&i, "eskiSubeKodu"), 10),
                              &kirp(&m(&i, "yeniSubeKodu"), 10), &m(&i, "mahiyet"), &m(&i, "adres")],
                        )
                        .map_err(hata)?
                        .get(0);
                    for y in satirlar(&i["yoneticiler"]) {
                        yonetici_yaz(c, alt_id, Some(iy), &y)?;
                    }
                }
                for y in satirlar(&sd["yoneticiler"]) {
                    yonetici_yaz(c, alt_id, None, &y)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn yonetici_yaz<C: GenericClient>(c: &mut C, alt: i64, isyeri: Option<i64>, y: &Value) -> Result<(), String> {
    c.execute(
        "INSERT INTO sorgu_sgk_isyeri_yonetici (alt_id, isyeri_id, tckn, uyruk, adi, soyadi, baba_adi, ana_adi, cinsiyet, dogum_tarihi, dogum_yeri, gorev, referans_no)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        &[&alt, &isyeri, &kirp(&m(y, "tcKimlikNo"), 20), &kirp(&m(y, "uyruk"), 20), &kirp(&m(y, "adi"), 120), &kirp(&m(y, "soyadi"), 120),
          &kirp(&m(y, "babaAdi"), 120), &kirp(&m(y, "anaAdi"), 120), &kirp(&m(y, "cinsiyet"), 20), &gun(y, "dogumTarihi"), &kirp(&m(y, "dogumYeri"), 120),
          &kirp(&m(y, "yoneticiKod"), 100), &kirp(&m(y, "referansNo"), 60)],
    )
    .map_err(hata)?;
    Ok(())
}

/// SGK Haciz yanıtındaki kayıt türleri.
pub fn haciz_satirlari(v: &Value) -> Vec<(String, bool)> {
    v["sorguSonucDVO"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let t = m(x, "kisiTipString");
            (!t.is_empty()).then(|| (t, x["show"].as_bool().unwrap_or(false)))
        })
        .collect()
}

pub fn sgk_haciz_yaz<C: GenericClient>(c: &mut C, sorgu: i64, v: &Value) -> Result<(), String> {
    for (i, (tur, show)) in haciz_satirlari(v).into_iter().enumerate() {
        c.execute(
            "INSERT INTO sorgu_sgk_haciz (sorgu_id, sira, kayit_turu, talep_eklenebilir) VALUES ($1, $2, $3, $4)",
            &[&sorgu, &(i as i32), &kirp(&tur, 200), &show],
        )
        .map_err(hata)?;
    }
    Ok(())
}

// ── Panel için okuma ────────────────────────────────────────────────────────────────────────────

pub fn sgk_sonuclari<C: GenericClient>(c: &mut C, sorgu: i64) -> Result<Value, String> {
    let mut out = Vec::new();
    for a in c.query("SELECT id, alt_tur, durum, mesaj, sorgu_tarihi FROM sorgu_sgk_alt WHERE sorgu_id = $1 ORDER BY id", &[&sorgu]).map_err(hata)? {
        let (id, alt): (i64, String) = (a.get(0), a.get(1));
        let ad = alt_bul(&alt).map(|x| x.2).unwrap_or("");
        let kayitlar: Vec<Value> = match alt.as_str() {
            "ssk_calisan" | "kamu_calisan" => c
                .query(
                    "SELECT kapsam, sicil_no, to_char(ilk_ise_giris, 'DD.MM.YYYY'), isyeri_unvan, isyeri_adresi, isyeri_sicil_no, vergi_no, donem,
                            to_char(son_ise_giris, 'DD.MM.YYYY'), to_char(isten_cikis, 'DD.MM.YYYY'), araci_turu, asil_isveren_unvan, asil_isveren_vergi_no,
                            kurum, kurum_il, kurum_ilce, unvan, durum_kapsami, durum_aciklamasi, isveren_tckn, asil_isveren_adres, asil_isveren_sicil_no
                       FROM sorgu_sgk_calisma WHERE alt_id = $1 ORDER BY id",
                    &[&id],
                )
                .map_err(hata)?
                .iter()
                .map(|s| json!({"kapsam": s.get::<_, String>(0), "sicil": s.get::<_, String>(1), "ilk_giris": s.get::<_, Option<String>>(2),
                    "isyeri": s.get::<_, String>(3), "adres": s.get::<_, String>(4), "isyeri_sicil": s.get::<_, String>(5), "vergi": s.get::<_, String>(6),
                    "donem": s.get::<_, String>(7), "son_giris": s.get::<_, Option<String>>(8), "cikis": s.get::<_, Option<String>>(9),
                    "araci": s.get::<_, String>(10), "asil_isveren": s.get::<_, String>(11), "asil_vergi": s.get::<_, String>(12), "kurum": s.get::<_, String>(13),
                    "kurum_il": s.get::<_, String>(14), "kurum_ilce": s.get::<_, String>(15), "unvan": s.get::<_, String>(16),
                    "durum_kapsami": s.get::<_, String>(17), "durum_aciklamasi": s.get::<_, String>(18), "isveren_kimlik": s.get::<_, String>(19),
                    "asil_adres": s.get::<_, String>(20), "asil_sicil": s.get::<_, String>(21)}))
                .collect(),
            "ssk_emekli" | "kamu_emekli" | "bagkur_emekli" => c
                .query(
                    "SELECT kapsam, sicil_no, tahsis_no, to_char(aylik_baslangic, 'DD.MM.YYYY'), banka, sube, aylik_turu, pay, payda, aylik_durumu,
                            aylik::float8, brut_aylik::float8, toplam::float8, kesinti::float8, donem, odeme_donemi, yakinlik, unvan,
                            banka_il, derece_kademe, aylik_periyot, ek_odeme::float8, saglik_kesintisi::float8, aylik_gelir_katsayisi, tahsis_il
                       FROM sorgu_sgk_emeklilik WHERE alt_id = $1 ORDER BY id",
                    &[&id],
                )
                .map_err(hata)?
                .iter()
                .map(|s| json!({"kapsam": s.get::<_, String>(0), "sicil": s.get::<_, String>(1), "tahsis": s.get::<_, String>(2),
                    "baslangic": s.get::<_, Option<String>>(3), "banka": s.get::<_, String>(4), "sube": s.get::<_, String>(5), "aylik_turu": s.get::<_, String>(6),
                    "pay": s.get::<_, String>(7), "payda": s.get::<_, String>(8), "durum": s.get::<_, String>(9), "aylik": s.get::<_, Option<f64>>(10),
                    "brut": s.get::<_, Option<f64>>(11), "toplam": s.get::<_, Option<f64>>(12), "kesinti": s.get::<_, Option<f64>>(13),
                    "donem": s.get::<_, String>(14), "odeme_donemi": s.get::<_, String>(15), "yakinlik": s.get::<_, String>(16), "unvan": s.get::<_, String>(17),
                    "banka_il": s.get::<_, String>(18), "derece_kademe": s.get::<_, String>(19), "periyot": s.get::<_, String>(20),
                    "ek_odeme": s.get::<_, Option<f64>>(21), "saglik_kesintisi": s.get::<_, Option<f64>>(22), "katsayi": s.get::<_, String>(23),
                    "tahsis_il": s.get::<_, String>(24)}))
                .collect(),
            "bagkur_calisan" => c
                .query(
                    "SELECT bag_no, to_char(tescil_tarihi, 'DD.MM.YYYY'), to_char(terk_tarihi, 'DD.MM.YYYY'), terk_aciklama, meslek_il, meslek_ilce
                       FROM sorgu_sgk_bagkur WHERE alt_id = $1 ORDER BY id",
                    &[&id],
                )
                .map_err(hata)?
                .iter()
                .map(|s| json!({"bag_no": s.get::<_, String>(0), "tescil": s.get::<_, Option<String>>(1), "terk": s.get::<_, Option<String>>(2),
                    "terk_aciklama": s.get::<_, String>(3), "il": s.get::<_, String>(4), "ilce": s.get::<_, String>(5)}))
                .collect(),
            "isyeri" => {
                let mut l = Vec::new();
                for s in c
                    .query("SELECT id, sira_no, unvan, il, mahiyet, adres, eski_sube, yeni_sube FROM sorgu_sgk_isyeri WHERE alt_id = $1 ORDER BY id", &[&id])
                    .map_err(hata)?
                {
                    let iy: i64 = s.get(0);
                    let yon = yoneticiler(c, "isyeri_id = $1", iy)?;
                    l.push(json!({"sira_no": s.get::<_, String>(1), "unvan": s.get::<_, String>(2), "il": s.get::<_, String>(3),
                                  "mahiyet": s.get::<_, String>(4), "adres": s.get::<_, String>(5), "eski_sube": s.get::<_, String>(6),
                                  "yeni_sube": s.get::<_, String>(7), "yoneticiler": yon}));
                }
                l
            }
            _ => Vec::new(),
        };
        let mut satir = json!({"alt": alt, "ad": ad, "durum": a.get::<_, String>(2), "mesaj": a.get::<_, String>(3),
                               "sorgu_tarihi": a.get::<_, String>(4), "kayitlar": kayitlar});
        if alt == "isyeri" {
            // UYAP'ın iş yeri listesinden ayrı verdiği yetkililer (iş yerine bağlı değil).
            satir["yetkililer"] = Value::Array(yoneticiler(c, "alt_id = $1 AND isyeri_id IS NULL", id)?);
        }
        out.push(satir);
    }
    Ok(Value::Array(out))
}

/// İş yeri yöneticileri / yetkilileri (`kosul`: `isyeri_id = $1` ya da `alt_id = $1 AND isyeri_id IS NULL`).
fn yoneticiler<C: GenericClient>(c: &mut C, kosul: &str, id: i64) -> Result<Vec<Value>, String> {
    Ok(c
        .query(
            &format!(
                "SELECT btrim(adi || ' ' || soyadi), gorev, tckn, uyruk, baba_adi, ana_adi, cinsiyet, to_char(dogum_tarihi, 'DD.MM.YYYY'), dogum_yeri, referans_no
                   FROM sorgu_sgk_isyeri_yonetici WHERE {kosul} ORDER BY id"
            ),
            &[&id],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            json!({"ad": r.get::<_, String>(0), "gorev": r.get::<_, String>(1), "tckn": r.get::<_, String>(2), "uyruk": r.get::<_, String>(3),
                   "baba": r.get::<_, String>(4), "ana": r.get::<_, String>(5), "cinsiyet": r.get::<_, String>(6),
                   "dogum_tarihi": r.get::<_, Option<String>>(7), "dogum_yeri": r.get::<_, String>(8), "referans": r.get::<_, String>(9)})
        })
        .collect())
}

pub fn sgk_haciz_sonuclari<C: GenericClient>(c: &mut C, sorgu: i64) -> Result<Value, String> {
    Ok(Value::Array(
        c.query("SELECT kayit_turu, talep_eklenebilir FROM sorgu_sgk_haciz WHERE sorgu_id = $1 ORDER BY sira", &[&sorgu])
            .map_err(hata)?
            .iter()
            .map(|s| json!({"tur": s.get::<_, String>(0), "talep": s.get::<_, bool>(1)}))
            .collect(),
    ))
}

/// Borçlunun (kişi; bütün dosyalarda) işverenleri: en son görülen önce.
pub fn borclu_isverenleri<C: GenericClient>(c: &mut C, bag: i64) -> Result<Value, String> {
    Ok(Value::Array(
        c.query(
            "SELECT i.unvan, i.vergi_no, i.tur, bi.kapsam, to_char(bi.ise_giris, 'DD.MM.YYYY'), to_char(bi.isten_cikis, 'DD.MM.YYYY'), bi.donem,
                    bi.araci_turu, COALESCE(a.unvan, ''), to_char(bi.ilk_gorulme, 'DD.MM.YYYY'), to_char(bi.son_gorulme, 'DD.MM.YYYY'), bi.unvan
               FROM dosya_taraf x JOIN borclu_isveren bi ON bi.taraf_id = x.taraf_id JOIN isveren i ON i.id = bi.isveren_id
               LEFT JOIN isveren a ON a.id = bi.asil_isveren_id
              WHERE x.id = $1 ORDER BY bi.son_gorulme DESC, bi.id DESC",
            &[&bag],
        )
        .map_err(hata)?
        .iter()
        .map(|s| json!({"unvan": s.get::<_, String>(0), "vergi": s.get::<_, String>(1), "tur": s.get::<_, String>(2), "kapsam": s.get::<_, String>(3),
            "giris": s.get::<_, Option<String>>(4), "cikis": s.get::<_, Option<String>>(5), "donem": s.get::<_, String>(6), "araci": s.get::<_, String>(7),
            "asil_isveren": s.get::<_, String>(8), "ilk_gorulme": s.get::<_, Option<String>>(9), "son_gorulme": s.get::<_, Option<String>>(10),
            "gorev_unvani": s.get::<_, String>(11)}))
        .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_sonuclari() {
        let yok = json!({"sorguSonucDVO": {"level": 1, "errorCode": "PRTL_GNL_1-1",
            "params": ["Borçlunun 4/A (SSK) kapsamında aktif bir emeklilik kaydı bulunmamaktadır."]}, "sorguSonucu": false});
        assert_eq!(alt_sonucu("ssk_emekli", &Some(yok)), ("yok", "Borçlunun 4/A (SSK) kapsamında aktif bir emeklilik kaydı bulunmamaktadır.".to_string()));
        let ssk = json!({"sorguSonucDVO": {"ilkIseGirisTarihi": "23.03.2001", "sicilNo": "3501", "isyeriBilgileri": [{"isyeriUnvan": "X", "vergiNo": "1"}]}});
        assert_eq!(alt_sonucu("ssk_calisan", &Some(ssk)).0, "var");
        let bag = json!({"sorguSonucDVO": {"tescilKaydi4B": [{"bagNo": "1", "terkTarihi": "03.04.2026"}]}, "sorguSonucu": true, "hasData": false});
        assert_eq!(alt_sonucu("bagkur_calisan", &Some(bag)).0, "var", "terk edilmiş kayıt da kayıttır");
        let iy_yok = json!({"sorguSonucDVO": {"yoneticiler": [], "isyeriHataMesaji": "Borçluya ait SGK işyeri kaydı bulunmamaktadır.", "borcluKisiMi": true},
                            "sorguSonucu": true});
        assert_eq!(alt_sonucu("isyeri", &Some(iy_yok)), ("yok", "Borçluya ait SGK işyeri kaydı bulunmamaktadır.".to_string()), "sorguSonucu true'ya güvenilmez");
        let iy = json!({"sorguSonucDVO": {"isyerleri": [{"siraNo": "1", "unvan": "Ç M", "yoneticiler": [{"adi": "Ç", "yoneticiKod": "İŞVEREN"}]}]}});
        assert_eq!(alt_sonucu("isyeri", &Some(iy)).0, "var");
        let tek = json!({"sorguSonucDVO": {"emekliKaydi4C": {"sicilNo": "5", "bankaAdi": "ZİRAAT"}}});
        assert_eq!(alt_sonucu("kamu_emekli", &Some(tek)).0, "var", "tek kayıt nesne olarak gelebilir");
        let red = json!({"errorCode": "PRTL_AVKT_10104", "error": "kesinleştirilmediği için"});
        assert_eq!(alt_sonucu("ssk_calisan", &Some(red)).0, "reddedildi");
        assert_eq!(alt_sonucu("ssk_calisan", &None).0, "hata");
    }

    #[test]
    fn sgk_haciz_cozulur() {
        let v = json!({"sorguSonucDVO": [{"kisiTipString": "SSK İşvereni (Gerçek)", "show": false}, {"kisiTipString": "Bağ-Kur Sigortalı Aktif", "show": true},
                                          {"kisiTipString": "", "show": true}]});
        assert_eq!(haciz_satirlari(&v), vec![("SSK İşvereni (Gerçek)".to_string(), false), ("Bağ-Kur Sigortalı Aktif".to_string(), true)]);
    }
}
