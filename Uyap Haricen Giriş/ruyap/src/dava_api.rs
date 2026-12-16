//! Dava Takip Süreçleri uçları (13.12.2026): `/__cu__/veri/is/dava_…` (is_api dağıtıcısından; kişi ve yetki aynı).
//! Veri katmanı `dava_veri.rs`; sayfa `enjekte/dava.js`; İş Listesi'nin "Önerilen işler" sekmesi `enjekte/isler.js`.
//!
//!   GET  dava_dosyalar        ?yargi=0|1|3|6|25  — dava dosyaları (sıradaki duruşma, en yakın süre, sorumlu, taraflar)
//!   GET  dava_dosya           ?id=  — künye + duruşmalar, süreler, kararlar
//!   POST dava_elle_dosya      {yargi_turu, mahkeme, dosya_no, dava_turu, taraflar: [{rol, ad, kurum}]} → {id}
//!   POST dava_sorumlu         {dosya, sorumlu_id}
//!   GET  dava_durusmalar      ?ilk=&son=   · POST dava_durusma {…} → {id} · POST dava_durusma_sil {id}
//!   GET  dava_sureler         ?hepsi=1     · POST dava_sure {…} → {id}    · POST dava_sure_sil {id}
//!   GET  dava_kararlar                     · POST dava_karar {…} → {id}   · POST dava_karar_sil {id}
//!   GET  dava_kurallar · POST dava_kural {…} · GET dava_adli_tatil · POST dava_adli_tatil {yil, baslangic, bitis}
//!   GET  dava_oneriler        ?hepsi=1  · POST dava_oneri_onayla {id, baslik?, son_tarih?, son_saat?, sorumlu_id?} → {gorev}
//!   POST dava_oneri_reddet    {id}
//!   GET  dava_sabitler        yargı türleri, duruşma türleri ve durumları, süre durumları, roller
//!
//! Süre listesi ve öneriler okunmadan önce son günü geçmiş açık süreler "geçti" olur (`dava_veri::gecen_sureler`).

use chrono::NaiveDate;
use postgres::GenericClient;
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::dava_veri as dv;
use crate::is_veri::Kisi;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

fn tam(g: &Value, k: &str) -> Result<i64, String> {
    g[k].as_i64().ok_or_else(|| format!("{k} eksik."))
}

/// Dava dosyası rolleri (elle eklemede seçilir).
pub const DAVA_ROLLERI: &[(&str, &str)] = &[
    ("davaci", "Davacı"),
    ("davali", "Davalı"),
    ("sanik", "Sanık"),
    ("musteki", "Müşteki"),
    ("katilan", "Katılan"),
    ("supheli", "Şüpheli"),
    ("mudahil", "Müdahil"),
    ("basvurucu", "Başvurucu"),
    ("diger taraf", "Diğer Taraf"),
];

fn yargi_adi(y: i16) -> &'static str {
    dv::DAVA_YARGI_TURLERI.iter().find(|(k, _)| *k == y).map_or("", |(_, a)| *a)
}

/// Dosyaların künye özeti (liste satırlarına eklenir): mahkeme, esas no, yargı, taraflar.
/// UYAP'tan alınan dava ayrıntısı (dava dosya penceresi "Nedir"; `icra_kayit::dosya_ayrinti_kaydet`). Hukukta
/// `hukuk_dava_detay`, cezada `ceza_dava_detay.ayrinti`ten bilinen adlar; alınmadıysa null.
fn dava_detay<C: GenericClient>(c: &mut C, id: i64) -> Result<Value, String> {
    let z = |r: &postgres::Row, i: usize| r.get::<_, Option<chrono::NaiveDateTime>>(i).map(|t| t.format("%Y-%m-%d %H:%M").to_string());
    if let Some(r) = c
        .query_opt(
            "SELECT dava_acilis_turu, dava_turleri, ilgili_dosya_listesi, ilgili_dava_listesi, ilgili_seri_dava_listesi, birlesen_dosya_listesi,
                    (durusma_tarihi AT TIME ZONE 'Europe/Istanbul'), (basvuruya_birakilma_tarihi AT TIME ZONE 'Europe/Istanbul'),
                    (guncelleme AT TIME ZONE 'Europe/Istanbul')
               FROM hukuk_dava_detay WHERE dosya_id = $1",
            &[&id],
        )
        .map_err(hata)?
    {
        let m = |i: usize| r.get::<_, String>(i);
        return Ok(json!({
            "acilis_turu": m(0), "dava_turleri": m(1), "ilgili_dosyalar": m(2), "ilgili_davalar": m(3), "ilgili_seri_davalar": m(4),
            // Elle eklenen dosyada da satır var (konu için): açılış türünü yalnız UYAP ayrıntısı doldurur.
            "birlesen_dosyalar": m(5), "sonraki_durusma": z(&r, 6), "basvuruya_birakilma": z(&r, 7),
            "alinma": if m(0).trim().is_empty() { None } else { z(&r, 8) },
        }));
    }
    if let Some(r) = c
        .query_opt("SELECT ayrinti, (guncelleme AT TIME ZONE 'Europe/Istanbul') FROM ceza_dava_detay WHERE dosya_id = $1", &[&id])
        .map_err(hata)?
    {
        let a: Value = r.get(0);
        let m = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        let sonraki = a.get("durusmaTarihi").and_then(crate::icra_veri::tarih::coz).map(|t| t.format("%Y-%m-%d %H:%M").to_string());
        return Ok(json!({
            "acilis_turu": m("davaAcilisTuruStr"), "dava_turleri": m("davaTurleriStr"), "ilgili_dosyalar": m("ilgiliDosyaListesiStr"),
            "ilgili_davalar": m("ilgiliDavaListesiStr"), "ilgili_seri_davalar": "", "birlesen_dosyalar": m("birlesenDosyaListStr"),
            "sonraki_durusma": sonraki, "basvuruya_birakilma": null,
            "alinma": if a.as_object().is_none_or(|o| o.is_empty()) { None } else { z(&r, 1) },
        }));
    }
    Ok(Value::Null)
}

fn dosya_kunyeleri<C: GenericClient>(c: &mut C, idler: &[i64]) -> Result<HashMap<i64, Value>, String> {
    let mut taraflar: HashMap<i64, Vec<Value>> = HashMap::new();
    if idler.is_empty() {
        return Ok(HashMap::new());
    }
    let tsql = format!(
        "SELECT dt.dosya_id, dt.rol, {ad} FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id
          WHERE dt.dosya_id = ANY($1) AND dt.uyapta_gorulmedi IS NULL ORDER BY dt.dosya_id, dt.sira, dt.id",
        ad = crate::icra_api::ad_sql("t")
    );
    for r in c.query(&tsql, &[&idler]).map_err(hata)? {
        taraflar.entry(r.get(0)).or_default().push(json!({"rol": crate::dosya_arama::rol_etiketi(&r.get::<_, String>(1)), "ad": r.get::<_, String>(2)}));
    }
    let mut out = HashMap::new();
    for r in c
        .query(
            "SELECT d.id, b.ad, d.dosya_no, d.yargi_turu, d.tur, d.durum, d.durum_kod, d.sorumlu_id, coalesce(u.ad, ''), b.birim_id LIKE 'elle-%',
                    coalesce(h.dava_turleri, ''), coalesce(cz.suc, ''), coalesce(iy.dava_konusu, '')
               FROM dosya d JOIN birim b ON b.id = d.birim_id LEFT JOIN kullanici u ON u.id = d.sorumlu_id
               LEFT JOIN hukuk_dava_detay h ON h.dosya_id = d.id LEFT JOIN ceza_dava_detay cz ON cz.dosya_id = d.id
               LEFT JOIN idari_yargi_detay iy ON iy.dosya_id = d.id
              WHERE d.id = ANY($1)",
            &[&idler],
        )
        .map_err(hata)?
    {
        let id: i64 = r.get(0);
        let yargi: i16 = r.get(3);
        let konu = [r.get::<_, String>(10), r.get::<_, String>(11), r.get::<_, String>(12)].into_iter().find(|s| !s.trim().is_empty()).unwrap_or_default();
        let durum: String = r.get(5);
        out.insert(
            id,
            json!({"id": id, "mahkeme": r.get::<_, String>(1), "dosya_no": r.get::<_, String>(2), "yargi_turu": yargi, "yargi": yargi_adi(yargi),
                   "tur": r.get::<_, String>(4), "durum": if durum.trim().is_empty() { if r.get::<_, i32>(6) == 0 { "Açık".to_string() } else { "Kapalı".to_string() } } else { durum },
                   "sorumlu_id": r.get::<_, Option<i64>>(7), "sorumlu": r.get::<_, String>(8), "elle": r.get::<_, bool>(9), "konu": konu,
                   "taraflar": taraflar.remove(&id).unwrap_or_default()}),
        );
    }
    Ok(out)
}

/// Dava dosyaları. Çok avukatlı oturum (14.12.2026): her satırda `avukatlar` (dosyada vekil avukatlarımızın çipleri:
/// id, kisa, renk, etiket); çalışanın göremeyeceği avukatların dosyaları listede yok (avukatı bilinmeyen görünür).
fn dava_dosyalari<C: GenericClient>(c: &mut C, k: &Kisi, yargi: Option<i16>, bugun: NaiveDate) -> Result<Value, String> {
    let kapsam = crate::avukat_veri::kisi_kapsami(c, k.id, k.yonetici)?;
    let la = crate::avukat_veri::ListeAvukatlari::oku(c)?;
    let rows = c
        .query(
            "SELECT d.id,
                    (SELECT min(u.tarih) FROM durusma u WHERE u.dosya_id = d.id AND u.durum = 'bekliyor' AND u.tarih >= $2),
                    (SELECT min(coalesce(s.elle_son_gun, s.son_gun)) FROM dava_sure s WHERE s.dosya_id = d.id AND s.durum = 'acik'),
                    (SELECT count(*) FROM is_oneri o WHERE o.dosya_id = d.id AND o.durum = 'bekliyor')
               FROM dosya d
              WHERE d.yargi_turu = ANY($3) AND ($1::smallint IS NULL OR d.yargi_turu = $1)
              ORDER BY d.id DESC",
            &[&yargi, &bugun, &dv::DAVA_YARGI_TURLERI.iter().map(|(k, _)| *k).collect::<Vec<i16>>()],
        )
        .map_err(hata)?;
    let rows: Vec<_> = rows.into_iter().filter(|r| crate::avukat_veri::satir_kapsamda(&kapsam, &la.dosyanin(r.get(0)))).collect();
    let idler: Vec<i64> = rows.iter().map(|r| r.get(0)).collect();
    let mut kunye = dosya_kunyeleri(c, &idler)?;
    Ok(Value::Array(
        rows.iter()
            .filter_map(|r| {
                let id: i64 = r.get(0);
                let mut v = kunye.remove(&id)?;
                v["avukatlar"] = Value::Array(la.dosyanin(id).iter().filter_map(|a| la.cipler.get(a).cloned()).collect());
                v["sonraki_durusma"] = json!(r.get::<_, Option<NaiveDate>>(1).map(|d| d.to_string()));
                v["en_yakin_sure"] = json!(r.get::<_, Option<NaiveDate>>(2).map(|d| d.to_string()));
                v["oneri"] = json!(r.get::<_, i64>(3));
                Some(v)
            })
            .collect(),
    ))
}

/// Liste satırlarına dosya künyesini ekler (`dosya` alanı → `kunye`).
fn kunye_ekle<C: GenericClient>(c: &mut C, mut satirlar: Vec<Value>) -> Result<Value, String> {
    let idler: Vec<i64> = satirlar.iter().filter_map(|s| s["dosya"].as_i64()).collect::<std::collections::HashSet<_>>().into_iter().collect();
    let kunye = dosya_kunyeleri(c, &idler)?;
    for s in satirlar.iter_mut() {
        if let Some(k) = s["dosya"].as_i64().and_then(|d| kunye.get(&d)) {
            s["kunye"] = k.clone();
        }
    }
    Ok(Value::Array(satirlar))
}

fn durusmalar<C: GenericClient>(c: &mut C, ilk: Option<NaiveDate>, son: Option<NaiveDate>) -> Result<Value, String> {
    let l: Vec<Value> = c
        .query(
            "SELECT id, dosya_id, tarih, to_char(saat, 'HH24:MI'), yer, tur, durum, sonuc, kaynak, uyap_sonuc, uyap_gorunmuyor IS NOT NULL FROM durusma
              WHERE ($1::date IS NULL OR tarih >= $1) AND ($2::date IS NULL OR tarih <= $2) ORDER BY tarih, saat NULLS LAST, id",
            &[&ilk, &son],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            let (tur, durum): (String, String) = (r.get(5), r.get(6));
            json!({"id": r.get::<_, i64>(0), "dosya": r.get::<_, i64>(1), "tarih": r.get::<_, NaiveDate>(2).to_string(),
                   "saat": r.get::<_, Option<String>>(3), "yer": r.get::<_, String>(4), "tur": tur.clone(),
                   "tur_etiket": etiket(dv::DURUSMA_TURLERI, &tur), "durum": durum.clone(), "durum_etiket": etiket(dv::DURUSMA_DURUMLARI, &durum),
                   "sonuc": r.get::<_, String>(7), "kaynak": r.get::<_, String>(8),
                   "uyap_sonuc": r.get::<_, String>(9), "uyap_gorunmuyor": r.get::<_, bool>(10)})
        })
        .collect();
    kunye_ekle(c, l)
}

fn etiket(l: &[(&str, &'static str)], k: &str) -> &'static str {
    l.iter().find(|(a, _)| *a == k).map_or("", |(_, e)| *e)
}

fn sureler<C: GenericClient>(c: &mut C, hepsi: bool) -> Result<Value, String> {
    let l: Vec<Value> = c
        .query(
            "SELECT s.id, s.dosya_id, s.ad, s.baslangic, s.son_gun, s.elle_son_gun, s.durum, s.aciklama, k.dogrulandi
               FROM dava_sure s LEFT JOIN sure_kurali k ON k.id = s.kural_id
              WHERE $1 OR s.durum = 'acik' ORDER BY (s.durum = 'acik') DESC, coalesce(s.elle_son_gun, s.son_gun), s.id",
            &[&hepsi],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            let (son, elle): (NaiveDate, Option<NaiveDate>) = (r.get(4), r.get(5));
            let durum: String = r.get(6);
            json!({"id": r.get::<_, i64>(0), "dosya": r.get::<_, i64>(1), "ad": r.get::<_, String>(2), "baslangic": r.get::<_, NaiveDate>(3).to_string(),
                   "son_gun": elle.unwrap_or(son).to_string(), "hesaplanan_son_gun": son.to_string(), "elle": elle.is_some(),
                   "durum": durum.clone(), "durum_etiket": etiket(dv::SURE_DURUMLARI, &durum), "aciklama": r.get::<_, String>(7),
                   "kural_dogrulanmadi": r.get::<_, Option<bool>>(8) == Some(false)})
        })
        .collect();
    kunye_ekle(c, l)
}

fn kararlar<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let l: Vec<Value> = c
        .query(
            "SELECT id, dosya_id, tur, karar_tarihi, karar_no, ozet, teblig_tarihi, kanun_yolu, kanun_yolu_basvuru, ust_mahkeme, ust_esas_no,
                    kesinlesme_tarihi FROM dava_karar ORDER BY karar_tarihi DESC NULLS LAST, id DESC",
            &[],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            let t = |i: usize| r.get::<_, Option<NaiveDate>>(i).map(|d| d.to_string());
            json!({"id": r.get::<_, i64>(0), "dosya": r.get::<_, i64>(1), "tur": r.get::<_, String>(2), "karar_tarihi": t(3),
                   "karar_no": r.get::<_, String>(4), "ozet": r.get::<_, String>(5), "teblig_tarihi": t(6), "kanun_yolu": r.get::<_, String>(7),
                   "kanun_yolu_basvuru": t(8), "ust_mahkeme": r.get::<_, String>(9), "ust_esas_no": r.get::<_, String>(10), "kesinlesme_tarihi": t(11)})
        })
        .collect();
    kunye_ekle(c, l)
}

/// Elle dava dosyası (UYAP'tan alınmadan; keşiften önce ve UYAP'ta erişilemeyen dosyalar için). Birim kodu `elle-…`;
/// UYAP'tan aynı mahkeme ve esas no geldiğinde bu kayıt benimsenir (keşif sonrası işi, plan "Bölüm 2").
pub fn elle_dosya<C: GenericClient>(c: &mut C, k: &Kisi, g: &Value) -> Result<i64, String> {
    let m = |a: &str| g[a].as_str().unwrap_or("").trim().to_string();
    let yargi = g["yargi_turu"].as_i64().and_then(|y| dv::DAVA_YARGI_TURLERI.iter().find(|(k, _)| i64::from(*k) == y)).ok_or("Yargı türü seçilmeli.")?.0;
    let (mahkeme, no, konu) = (m("mahkeme"), m("dosya_no"), m("dava_turu"));
    if mahkeme.is_empty() {
        return Err("Mahkemenin adı yazılmalı.".into());
    }
    if !no.contains('/') || crate::icra_veri::yil_sira(&no) == (0, 0) {
        return Err("Esas numarası 2026/123 biçiminde olmalı.".into());
    }
    let anahtar: String = crate::gunluk_rapor::daire_anahtari(&mahkeme).chars().filter(|c| c.is_ascii_alphanumeric()).take(26).collect();
    let (tur_kod, tur) = match yargi {
        0 => (3, "Ceza Dava Dosyası"),
        1 => (15, "Hukuk Dava Dosyası"),
        3 => (0, "Soruşturma"),
        25 => (0, "Arabuluculuk"),
        _ => (0, "Esas"),
    };
    let kunye = json!({"birimId": format!("elle-{anahtar}"), "birimAdi": mahkeme, "dosyaNo": no, "dosyaTurKod": tur_kod, "dosyaTur": tur,
                       "dosyaDurumKod": 0, "dosyaDurum": "Açık"});
    let mut tx = c.transaction().map_err(hata)?;
    let (id, yeni) = crate::icra_veri::dosya_kunyesi_kaydet(&mut tx, &kunye, Some(yargi))?;
    if !yeni {
        return Err("Bu mahkemede bu esas numarasıyla bir dosya zaten var.".into());
    }
    tx.execute("UPDATE dosya SET sorumlu_id = $2 WHERE id = $1", &[&id, &k.id]).map_err(hata)?;
    let taraflar: Vec<Value> = g["taraflar"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter(|t| !t["ad"].as_str().unwrap_or("").trim().is_empty())
                .map(|t| {
                    let rol = t["rol"].as_str().unwrap_or("diger taraf");
                    json!({"adi": t["ad"].as_str().unwrap_or("").trim(), "rol": DAVA_ROLLERI.iter().find(|(k, _)| *k == rol).map_or("Diğer Taraf", |(_, e)| *e),
                           "kisiKurum": if t["kurum"].as_bool().unwrap_or(false) { "Kurum" } else { "Kişi" }})
                })
                .collect()
        })
        .unwrap_or_default();
    crate::icra_kayit::dosya_taraf_kaydet(&mut tx, id, &taraflar, &|_: &str| {})?;
    if !konu.is_empty() {
        let konu = crate::icra_veri::kirp(&konu, 500);
        match yargi {
            1 | 25 => tx.execute("INSERT INTO hukuk_dava_detay (dosya_id, dava_turleri) VALUES ($1, $2)", &[&id, &konu]),
            6 => tx.execute("INSERT INTO idari_yargi_detay (dosya_id, dava_konusu) VALUES ($1, $2)", &[&id, &konu]),
            _ => tx.execute("INSERT INTO ceza_dava_detay (dosya_id, suc) VALUES ($1, $2)", &[&id, &konu]),
        }
        .map_err(hata)?;
    }
    tx.commit().map_err(hata)?;
    Ok(id)
}

fn adli_tatiller_json<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<Value, String> {
    use chrono::Datelike;
    let kayitli = dv::adli_tatiller(c)?;
    Ok(Value::Array(
        (bugun.year() - 1..=bugun.year() + 1)
            .map(|y| {
                let (b, s) = kayitli.get(&y).copied().unwrap_or_else(|| dv::varsayilan_adli_tatil(y));
                json!({"yil": y, "baslangic": b.to_string(), "bitis": s.to_string(), "kayitli": kayitli.contains_key(&y)})
            })
            .collect(),
    ))
}

fn tarih_q(q: &HashMap<String, String>, k: &str) -> Option<NaiveDate> {
    q.get(k).and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
}

/// `uc` "dava_" önekinden sonrası. Bilinmeyen uç: `Ok(None)`.
pub fn dagit<C: GenericClient>(
    c: &mut C,
    k: &Kisi,
    yontem: &str,
    uc: &str,
    q: &HashMap<String, String>,
    g: &Value,
    bugun: NaiveDate,
) -> Result<Option<Value>, String> {
    let liste = |l: &[(&str, &str)]| -> Value { Value::Array(l.iter().map(|(k, a)| json!({"kod": k, "ad": a})).collect()) };
    Ok(Some(match (yontem, uc) {
        ("GET", "sabitler") => json!({
            "yargi": dv::DAVA_YARGI_TURLERI.iter().map(|(k, a)| json!({"kod": k, "ad": a})).collect::<Vec<_>>(),
            "durusma_turleri": liste(dv::DURUSMA_TURLERI), "durusma_durumlari": liste(dv::DURUSMA_DURUMLARI),
            "sure_durumlari": liste(dv::SURE_DURUMLARI), "roller": liste(DAVA_ROLLERI), "bugun": bugun.to_string(),
        }),
        ("GET", "dosyalar") => dava_dosyalari(c, k, q.get("yargi").and_then(|s| s.trim().parse::<i16>().ok()), bugun)?,
        ("GET", "dosya") => {
            let id = q.get("id").and_then(|s| s.trim().parse::<i64>().ok()).ok_or("id eksik.")?;
            let mut v = dv::dosya_dava_bilgisi(c, id)?;
            v["kunye"] = dosya_kunyeleri(c, &[id])?.remove(&id).unwrap_or(Value::Null);
            v["detay"] = dava_detay(c, id)?;
            v
        }
        ("POST", "elle_dosya") => json!({"id": elle_dosya(c, k, g)?}),
        ("POST", "sorumlu") => {
            dv::sorumlu_ata(c, tam(g, "dosya")?, g["sorumlu_id"].as_i64())?;
            Value::Null
        }
        ("GET", "durusmalar") => durusmalar(c, tarih_q(q, "ilk"), tarih_q(q, "son"))?,
        ("POST", "durusma") => json!({"id": dv::durusma_kaydet(c, k, g)?}),
        ("POST", "durusma_sil") => {
            dv::durusma_sil(c, tam(g, "id")?)?;
            Value::Null
        }
        ("GET", "sureler") => {
            dv::gecen_sureler(c, bugun)?;
            sureler(c, q.get("hepsi").map(String::as_str) == Some("1"))?
        }
        ("POST", "sure") => json!({"id": dv::sure_kaydet(c, k, g)?}),
        ("POST", "sure_sil") => {
            dv::sure_sil(c, tam(g, "id")?)?;
            Value::Null
        }
        ("GET", "kararlar") => kararlar(c)?,
        ("POST", "karar") => json!({"id": dv::karar_kaydet(c, k, g)?}),
        ("POST", "karar_sil") => {
            dv::karar_sil(c, tam(g, "id")?)?;
            Value::Null
        }
        ("GET", "kurallar") => dv::kurallar(c)?,
        ("POST", "kural") => {
            if !k.yonetici {
                return Err("Süre kurallarını yalnız yönetici değiştirebilir.".into());
            }
            json!({"id": dv::kural_kaydet(c, g)?})
        }
        ("GET", "adli_tatil") => adli_tatiller_json(c, bugun)?,
        ("POST", "adli_tatil") => {
            if !k.yonetici {
                return Err("Adli tatili yalnız yönetici değiştirebilir.".into());
            }
            let t = |a: &str| g[a].as_str().and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()).ok_or_else(|| format!("{a} geçersiz."));
            dv::adli_tatil_kaydet(c, tam(g, "yil")? as i32, t("baslangic")?, t("bitis")?)?;
            Value::Null
        }
        ("GET", "oneriler") => {
            dv::gecen_sureler(c, bugun)?;
            let l = dv::oneriler(c, k, q.get("hepsi").map(String::as_str) == Some("1"))?;
            kunye_ekle(c, l.as_array().cloned().unwrap_or_default())?
        }
        ("POST", "oneri_onayla") => json!({"gorev": dv::oneri_onayla(c, k, tam(g, "id")?, g, bugun)?}),
        ("POST", "oneri_reddet") => {
            dv::oneri_reddet(c, k, tam(g, "id")?)?;
            Value::Null
        }
        _ => return Ok(None),
    }))
}

/// Kişinin bekleyen öneri sayısı (İş Listesi sayacı).
pub fn oneri_sayisi<C: GenericClient>(c: &mut C, k: &Kisi) -> Result<i64, String> {
    c.query_one("SELECT count(*) FROM is_oneri WHERE durum = 'bekliyor' AND (sorumlu_id = $1 OR sorumlu_id IS NULL)", &[&k.id])
        .map(|r| r.get(0))
        .map_err(hata)
}

/// Uçtan uca (gerçek PostgreSQL; `dava_veri::veritabani_senaryosu`ndan sonra).
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    let bugun = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let k = crate::is_veri::kisi_bul(c, "dava-av@buro").unwrap().unwrap();
    let bos = HashMap::new();
    let cagir = |c: &mut postgres::Client, y: &str, uc: &str, q: &HashMap<String, String>, g: Value| dagit(c, &k, y, uc, q, &g, bugun);
    // Elle dava dosyası: taraflar, konu, sorumlu; aynısı ikinci kez eklenmez; biçimsiz no reddedilir.
    let g = json!({"yargi_turu": 0, "mahkeme": "Dava Denemesi 2. Asliye Ceza Mahkemesi", "dosya_no": "2026/77", "dava_turu": "Dolandırıcılık",
                   "taraflar": [{"rol": "musteki", "ad": "MÜŞTEKİ KİŞİ"}, {"rol": "sanik", "ad": "SANIK KİŞİ"}, {"rol": "sanik", "ad": " "}]});
    let id = cagir(c, "POST", "elle_dosya", &bos, g.clone()).unwrap().unwrap()["id"].as_i64().unwrap();
    assert!(cagir(c, "POST", "elle_dosya", &bos, g).unwrap_err().contains("zaten var"));
    assert!(cagir(c, "POST", "elle_dosya", &bos, json!({"yargi_turu": 1, "mahkeme": "X", "dosya_no": "77"})).unwrap_err().contains("biçiminde"));
    assert!(cagir(c, "POST", "elle_dosya", &bos, json!({"yargi_turu": 2, "mahkeme": "X", "dosya_no": "2026/1"})).unwrap_err().contains("Yargı türü"));
    let l = cagir(c, "GET", "dosyalar", &HashMap::from([("yargi".to_string(), "0".to_string())]), json!({})).unwrap().unwrap();
    let d = l.as_array().unwrap().iter().find(|x| x["id"] == json!(id)).expect("listede").clone();
    assert_eq!((&d["yargi"], &d["konu"], &d["elle"], &d["sorumlu"]), (&json!("Ceza"), &json!("Dolandırıcılık"), &json!(true), &json!("Avukat Bir")));
    assert_eq!(d["taraflar"].as_array().unwrap().len(), 2, "{}", d["taraflar"]);
    assert_eq!((&d["taraflar"][0]["rol"], &d["taraflar"][1]["rol"]), (&json!("Müşteki"), &json!("Sanık")));
    assert!(l.as_array().unwrap().iter().all(|x| x["yargi_turu"] == 0), "yargı süzgeci");
    // Duruşma → öneriler künyeyle; dosya satırında sıradaki duruşma ve öneri sayısı.
    cagir(c, "POST", "durusma", &bos, json!({"dosya": id, "tarih": "2026-12-22", "saat": "14:00", "tur": "durusma"})).unwrap();
    let o = cagir(c, "GET", "oneriler", &bos, json!({})).unwrap().unwrap();
    let bu: Vec<&Value> = o.as_array().unwrap().iter().filter(|x| x["dosya"] == json!(id)).collect();
    assert_eq!(bu.len(), 3);
    assert_eq!(bu[0]["kunye"]["dosya_no"], "2026/77");
    assert_eq!(oneri_sayisi(c, &k).unwrap() as usize, o.as_array().unwrap().len());
    let l = cagir(c, "GET", "dosyalar", &bos, json!({})).unwrap().unwrap();
    let d = l.as_array().unwrap().iter().find(|x| x["id"] == json!(id)).unwrap();
    assert_eq!((&d["sonraki_durusma"], &d["oneri"]), (&json!("2026-12-22"), &json!(3)));
    let du = cagir(c, "GET", "durusmalar", &HashMap::from([("ilk".to_string(), "2026-12-20".to_string())]), json!({})).unwrap().unwrap();
    assert!(du.as_array().unwrap().iter().any(|x| x["dosya"] == json!(id) && x["kunye"]["mahkeme"] == "Dava Denemesi 2. Asliye Ceza Mahkemesi"));
    // Kural yalnız yönetici; sabitler ve adli tatil.
    assert!(cagir(c, "POST", "kural", &bos, json!({"id": 1, "ad": "x", "miktar": 1, "birim": "gun"})).unwrap_err().contains("yönetici"));
    assert_eq!(cagir(c, "GET", "sabitler", &bos, json!({})).unwrap().unwrap()["yargi"].as_array().unwrap().len(), 5);
    assert_eq!(cagir(c, "GET", "adli_tatil", &bos, json!({})).unwrap().unwrap().as_array().unwrap().len(), 3);
    assert!(cagir(c, "GET", "yok_boyle", &bos, json!({})).unwrap().is_none());
    let dd = cagir(c, "GET", "dosya", &HashMap::from([("id".to_string(), id.to_string())]), json!({})).unwrap().unwrap();
    assert_eq!((dd["durusmalar"].as_array().unwrap().len(), &dd["kunye"]["konu"]), (1, &json!("Dolandırıcılık")));
    // Elle dosyanın ayrıntı satırı "UYAP'tan alındı" sayılmaz.
    assert_eq!(dd["detay"]["alinma"], Value::Null, "{}", dd["detay"]);

    // Dava dosya penceresi (15.12.2026): UYAP ayrıntısı (dosyaAyrintiBilgileri_brd) hukukta bütün sütunlara yazılır;
    // sıradaki duruşma Duruşmalar'a bir kez girer, aynı gün ikinci kez yazılmaz.
    let hk = cagir(c, "POST", "elle_dosya", &bos, json!({"yargi_turu": 1, "mahkeme": "Dava Denemesi 3. Asliye Hukuk Mahkemesi", "dosya_no": "2026/88",
                                                         "dava_turu": "Alacak"})).unwrap().unwrap()["id"].as_i64().unwrap();
    let ayr = json!({"davaAcilisTuru": "1", "davaAcilisTuruStr": "Normal Dava", "davaTurleriStr": "Alacak (İtirazın İptali)",
                     "ilgiliDosyaListesiStr": "İstanbul 5. İcra Dairesi 2026/1234 Esas", "birlesenDosyaListStr": "",
                     "durusmaTarihiStr": "22/06/2099 10:30", "basvuruyaBirakilmaTarihiStr": ""});
    assert_eq!(crate::icra_kayit::dosya_ayrinti_kaydet(c, hk, &ayr).unwrap(), Some("hukuk"));
    assert_eq!(crate::icra_kayit::dosya_ayrinti_kaydet(c, hk, &ayr).unwrap(), Some("hukuk"));
    let hd = cagir(c, "GET", "dosya", &HashMap::from([("id".to_string(), hk.to_string())]), json!({})).unwrap().unwrap();
    let det = &hd["detay"];
    assert_eq!((&det["acilis_turu"], &det["dava_turleri"], &det["ilgili_dosyalar"], &det["sonraki_durusma"]),
               (&json!("Normal Dava"), &json!("Alacak (İtirazın İptali)"), &json!("İstanbul 5. İcra Dairesi 2026/1234 Esas"), &json!("2099-06-22 10:30")), "{det}");
    assert!(det["alinma"].is_string(), "{det}");
    let du = hd["durusmalar"].as_array().unwrap();
    assert_eq!(du.len(), 1, "{}", hd["durusmalar"]);
    assert_eq!((&du[0]["tarih"], &du[0]["saat"], &du[0]["kaynak"], &du[0]["uyap_gorunmuyor"]), (&json!("2099-06-22"), &json!("10:30"), &json!("uyap"), &json!(false)));
    // Evrak grupları (şema 0058): görevsizlikle gelen önceki dosyanın ve tevzi dosyasının evrakı ayrı işaretlenir;
    // grup bilgisi gelmeyen sonraki kayıt (eski biçim) grubu silmez.
    let liste = json!({"tumEvraklar": {
        "2026/88(Hukuk Dava Dosyası)": [{"birimEvrakNo": 40, "tur": "Duruşma Zaptı", "tip": "DOSYA", "onaylandigiTarih": "01/12/2026 10:00"}],
        "2025/9(Hukuk Dava Dosyası)": [{"birimEvrakNo": 5, "tur": "Görevsizlik Kararı", "tip": "DOSYA", "onaylandigiTarih": "01/03/2026 10:00"}],
        "2025/700(Hukuk Tevzi Dosyası)": [{"birimEvrakNo": 2, "tur": "Dava Dilekçesi", "tip": "GLN", "onaylandigiTarih": "01/01/2025 10:00"}]}});
    crate::icra_kayit::evrak_listesi_kaydet(c, hk, &crate::icra_tebligat::evraklari_duzle(&liste)).unwrap();
    crate::icra_kayit::evrak_listesi_kaydet(c, hk, &[json!({"birimEvrakNo": 5, "tur": "Görevsizlik Kararı", "tip": "DOSYA"})]).unwrap();
    let ev = crate::evrak_belge::dosya_evraklari(c, hk).unwrap();
    let diger: HashMap<i64, Value> = ev["evraklar"].as_array().unwrap().iter().map(|e| (e["no"].as_i64().unwrap(), e["diger_dosya"].clone())).collect();
    assert_eq!((&diger[&40], &diger[&5], &diger[&2]),
               (&Value::Null, &json!("2025/9 (Hukuk Dava Dosyası)"), &json!("2025/700 (Hukuk Tevzi Dosyası)")), "{ev}");
    // Ceza: yanıt saklanır, pencere bilinen adları gösterir.
    assert_eq!(crate::icra_kayit::dosya_ayrinti_kaydet(c, id, &json!({"davaTurleriStr": "Dolandırıcılık (TCK 157)"})).unwrap(), Some("ceza"));
    let cd = cagir(c, "GET", "dosya", &HashMap::from([("id".to_string(), id.to_string())]), json!({})).unwrap().unwrap();
    assert_eq!(cd["detay"]["dava_turleri"], "Dolandırıcılık (TCK 157)");
    assert!(cd["detay"]["alinma"].is_string());
}
